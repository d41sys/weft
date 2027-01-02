//! Overlays: dialogs, sheets, tips, cards and menus that open over the page, and the toasts
//! that come and go at its edge.

use weft::{Align, Builtin, Cross, Cx, El, Justify, Popup, Side, col, icon, row};
use weft_kit::{
    AlertDialog, Button, ButtonSize, ButtonVariant, Card, CardStyle, Dialog, Edge, EmojiPicker,
    HoverCard, HoverPlacement, InfoTip, Link, Popconfirm, Popover, PopoverForm, PopoverFormOption,
    PopoverFormState, PopupItem, PopupList, Segmented, Sheet, SheetStop, Switch, Tag,
    TeachingBubble, Text, TextInk, TextInput, Toast, ToastPlace, ToastStack, Tone, Tooltip, Tour,
    TourLabels, TourStep, TypeSize, TypeWeight, User,
};

use super::{TONES, st, st_mut};
use crate::App;
use crate::doc::{DocPage, Example, demos, note, readout, say};

/// A button that opens an overlay: its popup kind and whether it is open are told to tools. It
/// keeps its own width in the column of the example.
fn opener(cx: &Cx, key: &str, words: &str, open: bool, f: fn(&mut App)) -> El<App> {
    row().child(
        Button::new(key.to_string(), words)
            .variant(ButtonVariant::Secondary)
            .on_press(move |s: &mut App, _| f(s))
            .build(cx)
            .has_popup(Popup::Dialog)
            .expanded(open),
    )
}

// ---------------------------------------------------------------------------------------------
// Dialog

pub fn dialog(s: &App, cx: &Cx) -> El<App> {
    let d = st(s);
    let open = |w: f32| d.dialog == Some(w);
    DocPage::of("dialog")
        .example(
            Example::new(
                "dialog-basic",
                "Basic",
                col()
                    .gap(cx.theme().spacing.s3)
                    .child(opener(cx, "dialog-open", "Rename project", open(440.0), |s| {
                        st_mut(s).dialog = Some(440.0)
                    }))
                    .child(note(s, cx, "dialog", "Nothing done yet")),
            )
            .description("A title, a line on what it is for, a field and the actions that end it.")
            .code(
                r#"let [dim, panel] = Dialog::new("dialog-demo", "Rename project")
    .description("The new name shows in the sidebar and the window title.")
    .close_label("Close")
    .size(440.0)
    .initial_focus("dialog-name:input")
    .child(TextInput::new("dialog-name", "Name", &s.name).on_change(...).build(cx))
    .child(row().justify(Justify::End).child(cancel).child(save))
    .on_dismiss(|s: &mut App, _| s.dialog = None)
    .build(cx);
// Both go last in the root: root.child(dim).child(panel)"#,
            )
            .note("The focus goes to the field, Tab stays inside, and Escape or a press outside closes it and gives the focus back.")
            .note("It is built as two overlays, the dim and the panel; put both at the end of the root."),
        )
        .example(
            Example::new(
                "dialog-sizes",
                "Sizes",
                demos(cx)
                    .child(opener(cx, "dialog-small", "Small · 360", open(360.0), |s| {
                        st_mut(s).dialog = Some(360.0)
                    }))
                    .child(opener(cx, "dialog-large", "Large · 640", open(640.0), |s| {
                        st_mut(s).dialog = Some(640.0)
                    })),
            )
            .description("size sets the width of the panel.")
            .code(r#"Dialog::new("dialog-demo", "Rename project").size(640.0)"#),
        )
        .build(s, cx)
}

pub fn dialog_overlay(s: &App, cx: &Cx) -> Vec<El<App>> {
    let d = st(s);
    let Some(width) = d.dialog else {
        return Vec::new();
    };
    let t = cx.theme();
    let [dim, panel] = Dialog::new("dialog-demo", "Rename project")
        .description("The new name shows in the sidebar and the window title.")
        .close_label("Close")
        .size(width)
        .initial_focus("dialog-name:input")
        .child(
            TextInput::new("dialog-name", "Name", d.dialog_name.clone())
                .on_change(|s: &mut App, _, v| st_mut(s).dialog_name = v)
                .on_submit(|s: &mut App, _| save_name(s))
                .build(cx),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s2)
                .justify(Justify::End)
                .child(
                    Button::new("dialog-cancel", "Cancel")
                        .variant(ButtonVariant::Secondary)
                        .on_press(|s: &mut App, _| st_mut(s).dialog = None)
                        .build(cx),
                )
                .child(
                    Button::new("dialog-save", "Save")
                        .on_press(|s: &mut App, _| save_name(s))
                        .build(cx),
                ),
        )
        .on_dismiss(|s: &mut App, _| st_mut(s).dialog = None)
        .build(cx);
    vec![dim, panel]
}

fn save_name(s: &mut App) {
    let d = st_mut(s);
    d.dialog = None;
    let note = format!("Renamed to {}", d.dialog_name);
    say(s, "dialog", note);
}

// ---------------------------------------------------------------------------------------------
// AlertDialog

pub fn alert_dialog(s: &App, cx: &Cx) -> El<App> {
    let d = st(s);
    DocPage::of("alert-dialog")
        .example(
            Example::new(
                "alert-dialog-confirm",
                "Confirm",
                col()
                    .gap(cx.theme().spacing.s3)
                    .child(opener(
                        cx,
                        "alert-dialog-publish",
                        "Publish changes",
                        d.alert == Some(false),
                        |s| st_mut(s).alert = Some(false),
                    ))
                    .child(note(s, cx, "alert-dialog", "Nothing done yet")),
            )
            .description("A question with two answers; the focus starts on Cancel.")
            .code(
                r#"let [dim, panel] = AlertDialog::new(
    "alert-publish",
    "Publish changes?",
    "Everyone with access sees them at once.",
)
.labels("Cancel", "Publish")
.on_cancel(|s: &mut App, _| s.alert = None)
.on_confirm(|s: &mut App, _| s.alert = None)
.build(cx);"#,
            )
            .note("Escape is Cancel. A press outside does nothing: the person has to answer."),
        )
        .example(
            Example::new(
                "alert-dialog-destructive",
                "Destructive",
                opener(
                    cx,
                    "alert-dialog-delete",
                    "Delete repository",
                    d.alert == Some(true),
                    |s| st_mut(s).alert = Some(true),
                ),
            )
            .description("destructive paints the confirm button in danger.")
            .code(
                r#"AlertDialog::new("alert-delete", "Delete weft-kit?", "...")
    .labels("Keep it", "Delete")
    .destructive(true)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn alert_dialog_overlay(s: &App, cx: &Cx) -> Vec<El<App>> {
    let Some(destructive) = st(s).alert else {
        return Vec::new();
    };
    let dialog = if destructive {
        AlertDialog::new(
            "alert-delete",
            "Delete weft-kit?",
            "The repository, its issues and its releases go for good.",
        )
        .labels("Keep it", "Delete")
        .destructive(true)
    } else {
        AlertDialog::new(
            "alert-publish",
            "Publish changes?",
            "Everyone with access sees them at once.",
        )
        .labels("Cancel", "Publish")
    };
    let [dim, panel] = dialog
        .on_cancel(|s: &mut App, _| {
            let d = st_mut(s);
            d.alert = None;
            say(s, "alert-dialog", "Cancelled");
        })
        .on_confirm(move |s: &mut App, _| {
            let d = st_mut(s);
            d.alert = None;
            say(
                s,
                "alert-dialog",
                if destructive { "Deleted" } else { "Published" },
            );
        })
        .build(cx);
    vec![dim, panel]
}

// ---------------------------------------------------------------------------------------------
// Sheet

pub fn sheet(s: &App, cx: &Cx) -> El<App> {
    let d = st(s);
    let edges = [
        ("sheet-left", "Left", Edge::Left),
        ("sheet-right", "Right", Edge::Right),
        ("sheet-top", "Top", Edge::Top),
        ("sheet-bottom", "Bottom", Edge::Bottom),
    ];
    DocPage::of("sheet")
        .example(
            Example::new(
                "sheet-edges",
                "Edges",
                col()
                    .gap(cx.theme().spacing.s3)
                    .child(demos(cx).children(edges.into_iter().map(|(key, words, edge)| {
                        Button::new(key, words)
                            .variant(ButtonVariant::Secondary)
                            .on_press(move |s: &mut App, _| st_mut(s).sheet = Some((edge, false)))
                            .build(cx)
                            .has_popup(Popup::Dialog)
                            .expanded(d.sheet == Some((edge, false)))
                    })))
                    .child(note(s, cx, "sheet", "Nothing done yet")),
            )
            .description("A sheet comes from an edge and is as tall, or as wide, as the window.")
            .code(
                r#"let [dim, panel] = Sheet::new("sheet-demo", "Filters", Edge::Left)
    .description("Narrow the list down.")
    .close_label("Close")
    .child(...)
    .on_dismiss(|s: &mut App, _| s.sheet = None)
    .build(cx);"#,
            )
            .note("size is its width from the left or the right, and its height from the top or the bottom."),
        )
        .example(
            Example::new(
                "sheet-footer",
                "Handle, scrolling body and footer",
                opener(
                    cx,
                    "sheet-mobile",
                    "Open the bottom sheet",
                    d.sheet == Some((Edge::Bottom, true)),
                    |s| st_mut(s).sheet = Some((Edge::Bottom, true)),
                ),
            )
            .description("A bottom sheet as a phone draws it: a grab handle, a body that scrolls and a pinned footer.")
            .code(
                r#"Sheet::new("sheet-demo", "Share", Edge::Bottom)
    .size(320.0)
    .grab_handle(true)
    .scroll_body(true)
    .child(people)
    .footer(Button::new("sheet-done", "Done").build(cx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "sheet-stops",
                "Stops",
                opener(
                    cx,
                    "sheet-stops-open",
                    "Open the sheet with stops",
                    d.stops_open,
                    |s| st_mut(s).stops_open = true,
                ),
            )
            .description("Three heights to rest at. Drag the grip or the head, press the grip, or focus it and use the arrow keys; pulled down far enough, it closes.")
            .code(
                r#"Sheet::new("sheet-stops-demo", "Team", Edge::Bottom)
    .stops(
        [
            SheetStop::px("Peek", 200.0),
            SheetStop::part("Half", 0.5),
            SheetStop::part("Full", 1.0),
        ],
        &s.stops,
        |s: &mut App| &mut s.stops,
        "Sheet height",
    )
    .children(people)
    .on_dismiss(|s: &mut App, _| s.open = false)
    .build(cx)"#,
            )
            .note("The speed of the hand counts: a flick goes on to the next stop, a slow drag goes to the nearest."),
        )
        .build(s, cx)
}

const PEOPLE: [(&str, &str); 12] = [
    ("Ada Lovelace", "ada@weft.dev"),
    ("Grace Hopper", "grace@weft.dev"),
    ("Alan Turing", "alan@weft.dev"),
    ("Katherine Johnson", "katherine@weft.dev"),
    ("Edsger Dijkstra", "edsger@weft.dev"),
    ("Barbara Liskov", "barbara@weft.dev"),
    ("Donald Knuth", "donald@weft.dev"),
    ("Margaret Hamilton", "margaret@weft.dev"),
    ("Dennis Ritchie", "dennis@weft.dev"),
    ("Radia Perlman", "radia@weft.dev"),
    ("Ken Thompson", "ken@weft.dev"),
    ("Frances Allen", "frances@weft.dev"),
];

fn people(cx: &Cx) -> impl Iterator<Item = El<App>> {
    PEOPLE
        .into_iter()
        .map(|(name, mail)| User::new(name).secondary(mail).build(cx))
}

/// The sheet with stops.
fn stops_overlay(s: &App, cx: &Cx) -> Vec<El<App>> {
    Sheet::new("sheet-stops-demo", "Team", Edge::Bottom)
        .description("Everyone who works on weft.")
        .close_label("Close")
        .stops(
            [
                SheetStop::px("Peek", 200.0),
                SheetStop::part("Half", 0.5),
                SheetStop::part("Full", 1.0),
            ],
            &st(s).stops,
            |s: &mut App| &mut st_mut(s).stops,
            "Sheet height",
        )
        .children(people(cx))
        .on_dismiss(|s: &mut App, _| st_mut(s).stops_open = false)
        .build(cx)
        .into()
}

pub fn sheet_overlay(s: &App, cx: &Cx) -> Vec<El<App>> {
    if st(s).stops_open {
        return stops_overlay(s, cx);
    }
    let Some((edge, rich)) = st(s).sheet else {
        return Vec::new();
    };
    let t = cx.theme();
    let done = |cx: &Cx| {
        Button::new("sheet-done", "Done")
            .on_press(|s: &mut App, _| {
                let d = st_mut(s);
                d.sheet = None;
                say(s, "sheet", "Done");
            })
            .build(cx)
    };
    let sheet = if rich {
        Sheet::new("sheet-demo", "Share", edge)
            .description("People who can open this file.")
            .size(320.0)
            .grab_handle(true)
            .scroll_body(true)
            .children(people(cx))
            .footer(row().w_full().justify(Justify::End).child(done(cx)))
    } else {
        let title = match edge {
            Edge::Left => "Filters",
            Edge::Right => "Details",
            Edge::Top => "Search",
            Edge::Bottom => "Actions",
        };
        Sheet::new("sheet-demo", title, edge)
            .description("A sheet comes from an edge of the window.")
            .child(
                Text::new("Tab stays inside it; Escape and a press outside close it.")
                    .ink(TextInk::Muted)
                    .wrap(true)
                    .build(cx),
            )
            .child(
                row()
                    .w_full()
                    .gap(t.spacing.s2)
                    .justify(Justify::End)
                    .child(done(cx)),
            )
    };
    let [dim, panel] = sheet
        .close_label("Close")
        .on_dismiss(|s: &mut App, _| st_mut(s).sheet = None)
        .build(cx);
    vec![dim, panel]
}

// ---------------------------------------------------------------------------------------------
// Tooltip

pub fn tooltip(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let ghost = |key: &str, words: &str| {
        Button::new(key.to_string(), words)
            .variant(ButtonVariant::Secondary)
            .size(ButtonSize::Small)
            .build(cx)
    };
    let sides = [
        ("tooltip-top", "Top", Side::Top),
        ("tooltip-right", "Right", Side::Right),
        ("tooltip-bottom", "Bottom", Side::Bottom),
        ("tooltip-left", "Left", Side::Left),
    ];
    DocPage::of("tooltip")
        .example(
            Example::new(
                "tooltip-hover",
                "On hover and focus",
                row().child(
                    Tooltip::new(
                        "tooltip-live",
                        weft_kit::IconButton::new("tooltip-live-button", "Copy link", Builtin::Copy)
                            .variant(ButtonVariant::Secondary)
                            .build(cx),
                        "Copy link",
                    )
                    .bind(&d.tooltip, |s: &mut App| &mut st_mut(s).tooltip)
                    .build(cx),
                ),
            )
            .description("It opens after the pointer rests a moment, at once for the keyboard, and Escape closes it.")
            .code(
                r#"Tooltip::new("copy", IconButton::new("copy-button", "Copy link", Builtin::Copy).build(cx), "Copy link")
    .bind(&s.tip, |s: &mut App| &mut s.tip)
    .build(cx)"#,
            )
            .note("Keep a TooltipModel in the state; the trigger is rekeyed <key>:anchor and the tip is <key>:tip."),
        )
        .example(
            Example::new(
                "tooltip-sides",
                "Sides",
                row()
                    .w_full()
                    .justify(Justify::SpaceAround)
                    .pad_xy(t.spacing.s6, t.spacing.s6)
                    .children(sides.into_iter().map(|(key, words, side)| {
                        Tooltip::new(key, ghost(&format!("{key}-button"), words), words)
                            .side(side)
                            .open(true)
                            .build(cx)
                    })),
            )
            .description("side picks where it opens when there is room; open(true) holds it open.")
            .code(r#"Tooltip::new("tip", trigger, "Right").side(Side::Right).open(true).build(cx)"#),
        )
        .example(
            Example::new(
                "tooltip-rich",
                "Shortcut and description",
                row()
                    .w_full()
                    .gap(220.0)
                    .pad_xy(t.spacing.s4, t.spacing.s4)
                    .child(
                        Tooltip::new("tooltip-shortcut", ghost("tooltip-shortcut-button", "Save"), "Save")
                            .shortcut(["⌘", "S"])
                            .side(Side::Right)
                            .open(true)
                            .build(cx),
                    )
                    .child(
                        Tooltip::new("tooltip-description", ghost("tooltip-description-button", "Deploy"), "Deploy to production")
                            .description("Builds main and moves the live alias when the checks pass.")
                            .shortcut(["⌘", "D"])
                            .side(Side::Right)
                            .open(true)
                            .build(cx),
                    ),
            )
            .description("A shortcut shows after the words; a description turns it into a small card.")
            .code(
                r#"Tooltip::new("deploy", trigger, "Deploy to production")
    .description("Builds main and moves the live alias when the checks pass.")
    .shortcut(["⌘", "D"])
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// InfoTip

pub fn info_tip(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let label = |words: &str| {
        Text::new(words)
            .weight(TypeWeight::Medium)
            .ink(TextInk::Strong)
            .build(cx)
    };
    DocPage::of("info-tip")
        .example(
            Example::new(
                "info-tip-field",
                "Beside a label",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s1)
                    .child(label("Rate limit"))
                    .child(
                        InfoTip::new(
                            "info-tip-rate",
                            "More information",
                            "Requests per minute for each key; the 429 response says when to retry.",
                        )
                        .bind(&d.info_tip, |s: &mut App| &mut st_mut(s).info_tip)
                        .build(cx),
                    ),
            )
            .description("A small icon that explains the word before it, on hover or when the keyboard reaches it.")
            .code(
                r#"InfoTip::new("rate", "More information", "Requests per minute for each key; ...")
    .bind(&s.tip, |s: &mut App| &mut s.tip)
    .build(cx)"#,
            )
            .note("The sentence is also the icon's description for tools, so it is read without hovering."),
        )
        .example(
            Example::new(
                "info-tip-open",
                "Side and size",
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s1)
                    .pad_xy(0.0, t.spacing.s2)
                    .child(label("Retention"))
                    .child(
                        InfoTip::new(
                            "info-tip-retention",
                            "More information",
                            "Logs older than 30 days are deleted.",
                        )
                        .size(ButtonSize::Compact)
                        .side(Side::Right)
                        .open(true)
                        .build(cx),
                    ),
            )
            .code(
                r#"InfoTip::new("retention", "More information", "Logs older than 30 days are deleted.")
    .size(ButtonSize::Compact)
    .side(Side::Right)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// HoverCard

fn profile_card(cx: &Cx) -> El<App> {
    let t = cx.theme();
    col()
        .w(240.0)
        .gap(t.spacing.s2)
        .child(
            User::new("Ada Lovelace")
                .secondary("@ada · Analyst")
                .presence(weft_kit::Presence::Available)
                .build(cx),
        )
        .child(
            Text::new("Wrote the first program, for an engine that was never built.")
                .size(TypeSize::Sm)
                .ink(TextInk::Muted)
                .wrap(true)
                .build(cx),
        )
        .child(
            row()
                .gap(t.spacing.s1)
                .child(Tag::new("Maths").build(cx))
                .child(Tag::new("Engines").build(cx)),
        )
}

pub fn hover_card(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let tile = |key: &str, words: &str| {
        Card::new()
            .style(CardStyle::Sunken)
            .child(
                col()
                    .w(220.0)
                    .h(120.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .gap(t.spacing.s1)
                    .child(
                        icon(Builtin::Image)
                            .size(28.0)
                            .color(t.colors.text_muted)
                            .el(),
                    )
                    .child(Text::new(words).ink(TextInk::Muted).build(cx)),
            )
            .build(cx)
            .key(key.to_string())
            .focusable()
            .focus_ring(t.colors.focus_ring)
    };
    DocPage::of("hover-card")
        .example(
            Example::new(
                "hover-card-side",
                "Beside the trigger",
                row().child(
                    HoverCard::new(
                        "hover-card-ada",
                        "About Ada",
                        Link::new("hover-card-ada-link", "@ada")
                            .on_press(|s: &mut App, _| say(s, "hover-card", "Opened @ada"))
                            .build(cx),
                        profile_card(cx),
                    )
                    .bind(&d.hover_side, |s: &mut App| &mut st_mut(s).hover_side)
                    .build(cx),
                ),
            )
            .description("The card opens after the pointer rests on the trigger, or at once for the keyboard, and stays while the pointer is on either.")
            .code(
                r#"HoverCard::new("ada", "About Ada", Link::new("ada-link", "@ada").build(cx), card)
    .side(Side::Bottom)
    .bind(&s.hover, |s: &mut App| &mut s.hover)
    .build(cx)"#,
            )
            .note("The card does not take the focus; Escape or a press elsewhere closes it."),
        )
        .example(
            Example::new(
                "hover-card-cover",
                "Cover and cursor",
                demos(cx)
                    .child(
                        HoverCard::new(
                            "hover-card-tile",
                            "Photo actions",
                            tile("hover-card-tile-trigger", "Hover the photo"),
                            row()
                                .gap(t.spacing.s2)
                                .child(
                                    Button::new("hover-card-tile-open", "Open")
                                        .size(ButtonSize::Small)
                                        .on_press(|s: &mut App, _| {
                                            say(s, "hover-card", "Opened the photo")
                                        })
                                        .build(cx),
                                )
                                .child(
                                    Button::new("hover-card-tile-share", "Share")
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Small)
                                        .build(cx),
                                ),
                        )
                        .placement(HoverPlacement::Cover)
                        .bind(&d.hover_cover, |s: &mut App| &mut st_mut(s).hover_cover)
                        .build(cx),
                    )
                    .child(
                        HoverCard::new(
                            "hover-card-cursor",
                            "Pointer preview",
                            tile("hover-card-cursor-trigger", "Move over me"),
                            Text::new("I follow the pointer").build(cx),
                        )
                        .placement(HoverPlacement::Cursor)
                        .bind(&d.hover_cursor, |s: &mut App| &mut st_mut(s).hover_cursor)
                        .build(cx),
                    )
                    .child(note(s, cx, "hover-card", "Nothing opened yet")),
            )
            .description("Cover lays the card over the trigger, for actions on a tile; Cursor follows the pointer.")
            .code(
                r#"HoverCard::new("tile", "Photo actions", tile, actions)
    .placement(HoverPlacement::Cover)
    .build(cx);
HoverCard::new("preview", "Pointer preview", tile, preview)
    .placement(HoverPlacement::Cursor)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// Popover

pub fn popover(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let close = |s: &mut App, note: &str| {
        let d = st_mut(s);
        d.popover = None;
        say(s, "popover", note);
    };
    let mut share = row().child(opener(
        cx,
        "popover-share",
        "Share",
        d.popover == Some(0),
        |s| {
            let d = st_mut(s);
            d.popover = if d.popover == Some(0) { None } else { Some(0) };
        },
    ));
    if d.popover == Some(0) {
        share = share.child(
            Popover::new("popover-share-card", "popover-share", "Share this page")
                .description("Anyone with the link can read it.")
                .close_label("Close")
                .child(
                    row()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(
                            Button::new("popover-copy", "Copy link")
                                .size(ButtonSize::Small)
                                .icon(Builtin::Copy)
                                .on_press(move |s: &mut App, _| close(s, "Link copied"))
                                .build(cx),
                        )
                        .child(Tag::new("Public").tone(Tone::Success).build(cx)),
                )
                .on_dismiss(|s: &mut App, _| st_mut(s).popover = None)
                .build(cx),
        );
    }
    let mut beside = row().child(opener(
        cx,
        "popover-filter",
        "Filter",
        d.popover == Some(1),
        |s| {
            let d = st_mut(s);
            d.popover = if d.popover == Some(1) { None } else { Some(1) };
        },
    ));
    if d.popover == Some(1) {
        beside = beside.child(
            Popover::new("popover-filter-card", "popover-filter", "Filter runs")
                .leading(icon(Builtin::Filter).size(16.0).color(t.colors.accent).el())
                .placement(Side::Right, Cross::Center)
                .width(240.0)
                .child(
                    Switch::new("popover-filter-failed", "Failed only")
                        .on_change(move |s: &mut App, _, on| {
                            close(s, if on { "Failed only" } else { "All runs" })
                        })
                        .build(cx),
                )
                .on_dismiss(|s: &mut App, _| st_mut(s).popover = None)
                .build(cx),
        );
    }
    DocPage::of("popover")
        .example(
            Example::new(
                "popover-basic",
                "Basic",
                col()
                    .gap(t.spacing.s3)
                    .child(share)
                    .child(note(s, cx, "popover", "Nothing done yet")),
            )
            .description("A card of content against the button that opened it; the focus moves into it.")
            .code(
                r#"Button::new("share", "Share").on_press(...).build(cx)
    .has_popup(Popup::Dialog)
    .expanded(s.open);
if s.open {
    Popover::new("share-card", "share", "Share this page")
        .description("Anyone with the link can read it.")
        .close_label("Close")
        .child(...)
        .on_dismiss(|s: &mut App, _| s.open = false)
        .build(cx)
}"#,
            )
            .note("Escape closes it and gives the focus back; a press outside closes it and still reaches what was pressed."),
        )
        .example(
            Example::new("popover-placement", "Placement and a leading icon", beside)
                .description("placement takes the side and how it lines up along it.")
                .code(
                    r#"Popover::new("filter-card", "filter", "Filter runs")
    .leading(icon(Builtin::Filter).size(16.0).el())
    .placement(Side::Right, Cross::Center)
    .width(240.0)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// Popconfirm

pub fn popconfirm(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let toggle = |which: u8| {
        move |s: &mut App, _: &mut weft::Act| {
            let d = st_mut(s);
            d.popconfirm = if d.popconfirm == Some(which) {
                None
            } else {
                Some(which)
            };
        }
    };
    let answer = |note: &'static str| {
        move |s: &mut App, _: &mut weft::Act| {
            let d = st_mut(s);
            d.popconfirm = None;
            say(s, "popconfirm", note);
        }
    };
    let mut revoke = row().pad_xy(0.0, t.spacing.s7).child(
        Button::new("popconfirm-revoke", "Revoke key")
            .variant(ButtonVariant::Outline)
            .danger(true)
            .icon(Builtin::Trash)
            .on_press(toggle(0))
            .build(cx),
    );
    if d.popconfirm == Some(0) {
        revoke = revoke.child(
            Popconfirm::new(
                "popconfirm-danger",
                "popconfirm-revoke",
                "Revoke the production key?",
            )
            .description("Clients using it get 401 at once.")
            .confirm_label("Revoke")
            .on_confirm(answer("Key revoked"))
            .on_cancel(answer("Kept the key"))
            .build(cx),
        );
    }
    let mut archive = row().child(
        Button::new("popconfirm-archive", "Archive")
            .variant(ButtonVariant::Secondary)
            .icon(Builtin::Inbox)
            .on_press(toggle(1))
            .build(cx),
    );
    if d.popconfirm == Some(1) {
        archive = archive.child(
            Popconfirm::new(
                "popconfirm-neutral",
                "popconfirm-archive",
                "Archive this thread?",
            )
            .confirm_label("Archive")
            .cancel_label("Not now")
            .danger(false)
            .side(Side::Right)
            .on_confirm(answer("Archived"))
            .on_cancel(answer("Not archived"))
            .build(cx),
        );
    }
    DocPage::of("popconfirm")
        .example(
            Example::new(
                "popconfirm-danger-example",
                "Danger",
                col()
                    .gap(t.spacing.s3)
                    .child(revoke)
                    .child(note(s, cx, "popconfirm", "Nothing done yet")),
            )
            .description("A question beside the button, without dimming the window. It is danger unless told otherwise.")
            .code(
                r#"Popconfirm::new("revoke-confirm", "revoke", "Revoke the production key?")
    .description("Clients using it get 401 at once.")
    .confirm_label("Revoke")
    .on_confirm(|s: &mut App, _| { s.open = false; /* revoke */ })
    .on_cancel(|s: &mut App, _| s.open = false)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new("popconfirm-neutral-example", "Neutral, on a side", archive)
                .description("danger(false) for a step that can be undone; side places it.")
                .code(
                    r#"Popconfirm::new("archive-confirm", "archive", "Archive this thread?")
    .confirm_label("Archive")
    .cancel_label("Not now")
    .danger(false)
    .side(Side::Right)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// PopoverForm

pub fn popover_form(s: &App, cx: &Cx) -> El<App> {
    let d = st(s);
    let label = match d.form_option.as_str() {
        "issue" => "Report an issue",
        "idea" => "An idea",
        _ => "Helpful",
    };
    let form = PopoverForm::new("popover-form-live", "Send feedback", d.form_state)
        .title("Share quick feedback")
        .options(
            [
                PopoverFormOption::new("helpful", "Helpful"),
                PopoverFormOption::new("issue", "Report an issue"),
                PopoverFormOption::new("idea", "An idea"),
            ],
            Some(d.form_option.clone()),
        )
        .body(
            Text::new("The page reads well in both light and dark.")
                .ink(TextInk::Muted)
                .wrap(true)
                .build(cx),
        )
        .submit_label("Send")
        .submitted(
            format!("Thanks: {label}"),
            Some("It went to the triage queue.".to_string()),
        )
        .reset_label("Send another")
        .on_state(|s: &mut App, _, state| st_mut(s).form_state = state)
        .on_option(|s: &mut App, _, id| st_mut(s).form_option = id)
        .build(cx);
    DocPage::of("popover-form")
        .example(
            Example::new("popover-form-feedback", "Trigger, form, confirmation", form)
                .description("A pill that springs open into a form, and closes into a thank-you.")
                .code(
                    r#"PopoverForm::new("feedback", "Send feedback", s.state)
    .title("Share quick feedback")
    .options([PopoverFormOption::new("helpful", "Helpful"), ...], Some(s.option.clone()))
    .body(Text::new("...").build(cx))
    .submit_label("Send")
    .submitted("Thanks", Some("It went to the triage queue.".to_string()))
    .on_state(|s: &mut App, _, state| s.state = state)
    .on_option(|s: &mut App, _, id| s.option = id)
    .build(cx)"#,
                )
                .note("The app keeps the PopoverFormState: Closed, Open or Submitted."),
        )
        .example(
            Example::new(
                "popover-form-states",
                "Each state",
                demos(cx)
                    .child(
                        PopoverForm::new("popover-form-open", "Send feedback", PopoverFormState::Open)
                            .title("Rate this page")
                            .body(Text::new("Held open, with no handlers.").ink(TextInk::Muted).build(cx))
                            .build(cx),
                    )
                    .child(
                        PopoverForm::new(
                            "popover-form-submitted",
                            "Send feedback",
                            PopoverFormState::Submitted,
                        )
                        .submitted("Submitted", None)
                        .build(cx),
                    ),
            )
            .code(r#"PopoverForm::new("form", "Send feedback", PopoverFormState::Submitted).build(cx)"#),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// PopupList

pub fn popup_list(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let choose = |s: &mut App, _: &mut weft::Act, id: String| {
        let d = st_mut(s);
        d.popup = None;
        say(s, "popup-list", format!("Inserted {id}"));
    };
    let mut blocks = row().child(
        Button::new("popup-list-insert", "Insert block")
            .variant(ButtonVariant::Secondary)
            .icon(Builtin::Plus)
            .on_press(|s: &mut App, _| {
                let d = st_mut(s);
                d.popup = if d.popup == Some(0) { None } else { Some(0) };
            })
            .build(cx)
            .has_popup(Popup::ListBox)
            .expanded(d.popup == Some(0)),
    );
    if d.popup == Some(0) {
        blocks = blocks.child(
            PopupList::new(
                "popup-list-blocks",
                "popup-list-insert",
                "Blocks",
                vec![
                    PopupItem::new("heading", "Heading")
                        .icon(Builtin::TypeIcon)
                        .description("A section title")
                        .shortcut(["⌘", "1"]),
                    PopupItem::new("list", "List")
                        .icon(Builtin::List)
                        .description("Bullets or numbers"),
                    PopupItem::new("code", "Code")
                        .icon(Builtin::CodeXml)
                        .description("A block of code")
                        .shortcut(["⌘", "E"]),
                    PopupItem::new("table", "Table")
                        .icon(Builtin::Grid)
                        .description("Needs a paid plan")
                        .disabled(true),
                ],
            )
            .on_choose(choose)
            .on_dismiss(|s: &mut App| st_mut(s).popup = None)
            .build(cx),
        );
    }
    let mut empty = row().child(
        Button::new("popup-list-people", "Mention someone")
            .variant(ButtonVariant::Secondary)
            .icon(Builtin::AtSign)
            .on_press(|s: &mut App, _| {
                let d = st_mut(s);
                d.popup = if d.popup == Some(1) { None } else { Some(1) };
            })
            .build(cx)
            .has_popup(Popup::ListBox)
            .expanded(d.popup == Some(1)),
    );
    if d.popup == Some(1) {
        empty = empty.child(
            PopupList::new(
                "popup-list-empty",
                "popup-list-people",
                "People",
                Vec::new(),
            )
            .empty_text("Nobody to mention here")
            .on_dismiss(|s: &mut App| st_mut(s).popup = None)
            .build(cx),
        );
    }
    DocPage::of("popup-list")
        .example(
            Example::new(
                "popup-list-basic",
                "Icons, descriptions and shortcuts",
                col()
                    .gap(t.spacing.s3)
                    .child(blocks)
                    .child(note(s, cx, "popup-list", "Nothing inserted yet")),
            )
            .description("A floating listbox against an anchor: the arrow keys walk it, Enter takes a row, Escape closes it.")
            .code(
                r#"PopupList::new("blocks", "insert", "Blocks", vec![
    PopupItem::new("heading", "Heading").icon(Builtin::TypeIcon).description("A section title").shortcut(["⌘", "1"]),
    PopupItem::new("table", "Table").disabled(true),
])
.on_choose(|s: &mut App, _, id| s.insert(id))
.on_dismiss(|s: &mut App| s.open = false)
.build(cx)"#,
            )
            .note("Each row is an OptionRow keyed <key>:<id>; the focus starts on the active row."),
        )
        .example(
            Example::new("popup-list-empty-example", "Nothing to show", empty)
                .description("empty_text is what it says when there are no rows.")
                .code(
                    r#"PopupList::new("people", "mention", "People", Vec::new())
    .empty_text("Nobody to mention here")
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// Toast

const PLACES: [(ToastPlace, &str); 6] = [
    (ToastPlace::TopLeft, "Top left"),
    (ToastPlace::TopCenter, "Top"),
    (ToastPlace::TopRight, "Top right"),
    (ToastPlace::BottomLeft, "Bottom left"),
    (ToastPlace::BottomCenter, "Bottom"),
    (ToastPlace::BottomRight, "Bottom right"),
];

fn push(s: &mut App, toast: Toast) {
    let d = st_mut(s);
    d.toast_count += 1;
    d.toasts.push(toast);
}

pub fn toast(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let tones = demos(cx).children(TONES.into_iter().map(|(tone, name)| {
        Button::new(format!("toast-{}", name.to_lowercase()), name)
            .variant(ButtonVariant::Secondary)
            .on_press(move |s: &mut App, _| {
                let toast = match tone {
                    Tone::Danger => Toast::new(tone, "The upload failed: the disk is full.")
                        .title("Upload failed")
                        .sticky(),
                    Tone::Warning => Toast::new(tone, "Two files were skipped."),
                    Tone::Success => Toast::new(tone, "Changes saved."),
                    Tone::Accent => Toast::new(tone, "A new version is ready."),
                    Tone::Neutral => Toast::new(tone, "Link copied."),
                };
                push(s, toast)
            })
            .build(cx)
    }));
    let undo = Button::new("toast-undo", "Archive with undo")
        .icon(Builtin::Inbox)
        .on_press(|s: &mut App, _| {
            push(
                s,
                Toast::new(Tone::Neutral, "Conversation archived.").action("Undo"),
            )
        })
        .build(cx);
    let place = Segmented::new(
        "toast-place",
        "Where toasts show",
        PLACES.iter().map(|(_, name)| *name),
    )
    .selected(Some(d.toast_place))
    .size(ButtonSize::Small)
    .on_select(|s: &mut App, _, i| st_mut(s).toast_place = i)
    .build(cx);
    DocPage::of("toast")
        .example(
            Example::new(
                "toast-tones",
                "Tones",
                col()
                    .gap(t.spacing.s3)
                    .child(tones)
                    .child(readout(
                        cx,
                        "toast-readout",
                        format!(
                            "{} pushed, {} showing, {} waiting",
                            d.toast_count,
                            d.toasts.shown(),
                            d.toasts.len() - d.toasts.shown()
                        ),
                    )),
            )
            .description("A notice stays five seconds unless told otherwise; danger stays until it is closed.")
            .code(
                r#"// In the state: toasts: Toasts::new(3)
s.toasts.push(Toast::new(Tone::Success, "Changes saved."));
s.toasts.push(Toast::new(Tone::Danger, "The disk is full.").title("Upload failed").sticky());
// Last in the root:
ToastStack::new("toasts", "Notifications", "Close", &s.toasts, |s: &mut App| &mut s.toasts)
    .build(cx)"#,
            )
            .note("At most three show; the others wait their turn, and their time starts when they show.")
            .note("Time stands still while the pointer or the keyboard is in the stack."),
        )
        .example(
            Example::new(
                "toast-action",
                "An action",
                col()
                    .gap(t.spacing.s3)
                    .child(row().child(undo))
                    .child(note(s, cx, "toast", "Nothing undone yet")),
            )
            .description("A toast may offer one action; pressing it closes the toast and tells the app.")
            .code(
                r#"s.toasts.push(Toast::new(Tone::Neutral, "Conversation archived.").action("Undo"));
ToastStack::new(...).on_action(|s: &mut App, _, id| s.undo(id)).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "toast-place-example",
                "Place and stacking",
                col()
                    .gap(t.spacing.s3)
                    .child(place)
                    .child(
                        Switch::new("toast-stacked", "Stack them on one another")
                            .on(d.toast_stacked)
                            .on_change(|s: &mut App, _, on| st_mut(s).toast_stacked = on)
                            .build(cx),
                    ),
            )
            .description("place picks the corner or edge; stacked lays them on one another until the pointer comes.")
            .code(r#"ToastStack::new(...).place(ToastPlace::TopCenter).stacked(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn toast_stack(s: &App, cx: &Cx) -> El<App> {
    let d = st(s);
    ToastStack::new(
        "toasts-demo",
        "Notifications",
        "Close",
        &d.toasts,
        |s: &mut App| &mut st_mut(s).toasts,
    )
    .place(PLACES[d.toast_place.min(PLACES.len() - 1)].0)
    .stacked(d.toast_stacked)
    .on_action(|s: &mut App, _, _| say(s, "toast", "Undone"))
    .build(cx)
}

// ---------------------------------------------------------------------------------------------
// EmojiPicker

pub fn emoji_picker(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let inline = EmojiPicker::new("emoji-picker-inline", Default::default(), "")
        .bind(&d.emoji_inline, |s: &mut App| &mut st_mut(s).emoji_inline)
        .recent(["🚀", "✨", "👍", "⚡"])
        .selected(d.emoji_picked.clone())
        .on_select(|s: &mut App, _, g| st_mut(s).emoji_picked = Some(g))
        .build(cx);
    let reaction = d.emoji_reaction.clone().unwrap_or_default();
    let trigger = EmojiPicker::new("emoji-picker-react", Default::default(), "")
        .bind(&d.emoji_react, |s: &mut App| &mut st_mut(s).emoji_react)
        .trigger_button("Add reaction")
        .on_select(|s: &mut App, _, g| st_mut(s).emoji_reaction = Some(g))
        .build(cx);
    DocPage::of("emoji-picker")
        .example(
            Example::new(
                "emoji-picker-inline-example",
                "Inline",
                col().gap(t.spacing.s3).child(inline).child(readout(
                    cx,
                    "emoji-picker-note",
                    d.emoji_picked.as_ref().map_or_else(
                        || "Nothing picked yet".to_string(),
                        |g| format!("Picked {g}"),
                    ),
                )),
            )
            .description("A search field, the recent ones, category tabs and the grid.")
            .code(
                r#"EmojiPicker::new("emoji", EmojiCategory::Smileys, "")
    .bind(&s.emoji, |s: &mut App| &mut s.emoji)
    .recent(["🚀", "✨", "👍", "⚡"])
    .selected(s.picked.clone())
    .on_select(|s: &mut App, _, g| s.picked = Some(g))
    .build(cx)"#,
            )
            .note("bind keeps the search, the category and the open state in an EmojiPickerModel; on_select tells the app the pick."),
        )
        .example(
            Example::new(
                "emoji-picker-trigger",
                "From a button",
                col()
                    .gap(t.spacing.s3)
                    .child(row().child(trigger))
                    .child(readout(
                        cx,
                        "emoji-picker-reaction",
                        if reaction.is_empty() {
                            "No reaction yet".to_string()
                        } else {
                            format!("Reacted {reaction}")
                        },
                    )),
            )
            .description("trigger_button opens it in a dropdown; a pick closes it.")
            .code(
                r#"EmojiPicker::new("react", EmojiCategory::Smileys, "")
    .bind(&s.react, |s: &mut App| &mut s.react)
    .trigger_button("Add reaction")
    .on_select(|s: &mut App, _, g| s.reaction = Some(g))
    .build(cx)"#,
            )
            .note("trigger_icon uses a smiley icon button, and trigger the app's own element."),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------------------------
// Tour

pub fn tour(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("tour")
        .example(
            Example::new(
                "tour-window",
                "A tour of this window",
                col()
                    .gap(cx.theme().spacing.s3)
                    .child(opener(
                        cx,
                        "tour-start",
                        "Start the tour",
                        st(s).tour.is_open(),
                        |s| st_mut(s).tour.start(),
                    ))
                    .child(note(s, cx, "tour", "Not taken yet")),
            )
            .description("The light and the card slide from step to step. A step with no target has its card in the middle.")
            .code(
                r#"let steps = [
    TourStep::new("Welcome", "A short look round."),
    TourStep::new("Find a component", "Type part of its name.")
        .target("search")
        .side(Side::Right),
];
// labels: TourLabels { next, back, done, close }
Tour::new("tour-demo", steps, &s.tour, |s: &mut App| &mut s.tour, labels)
    .on_end(|s: &mut App, _, finished| s.toured = finished)
    .build(cx)"#,
            )
            .note("build returns what the root draws last: the light, then the card. A step scrolls its target into view."),
        )
        .build(s, cx)
}

pub fn tour_overlay(s: &App, cx: &Cx) -> Vec<El<App>> {
    let steps = [
        TourStep::new(
            "Welcome to the gallery",
            "Three places to know before you look round.",
        )
        .icon(Builtin::Compass),
        TourStep::new(
            "Find a component",
            "Type part of its name, or what it is for.",
        )
        .icon(Builtin::Search)
        .target("search")
        .side(Side::Right),
        TourStep::new(
            "See it light and dark",
            "Every page follows the appearance you choose here.",
        )
        .icon(Builtin::Moon)
        .target("theme"),
        TourStep::new("Take it again", "The tour starts from this button.")
            .icon(Builtin::Play)
            .target("tour-start"),
    ];
    Tour::new(
        "tour-demo",
        steps,
        &st(s).tour,
        |s: &mut App| &mut st_mut(s).tour,
        TourLabels {
            next: "Next".into(),
            back: "Back".into(),
            done: "Done".into(),
            close: "End tour".into(),
        },
    )
    .on_end(|s: &mut App, _, finished| {
        say(
            s,
            "tour",
            if finished {
                "Tour finished"
            } else {
                "Tour closed"
            },
        );
    })
    .build(cx)
}

// ---------------------------------------------------------------------------------------------
// TeachingBubble

const TOUR: [(&str, &str); 3] = [
    (
        "Find anything",
        "Press ⌘K to search pages, people and commands.",
    ),
    (
        "Pin what you use",
        "Drag a page to the sidebar to keep it one press away.",
    ),
    (
        "Share a view",
        "The link keeps the filters and the sort you chose.",
    ),
];

pub fn teaching_bubble(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let d = st(s);
    let step = d.tour_step.min(TOUR.len() - 1);
    let (title, body) = TOUR[step];
    DocPage::of("teaching-bubble")
        .example(
            Example::new(
                "teaching-bubble-tour",
                "A guided tour",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        TeachingBubble::new("teaching-bubble-live", title, body)
                            .step(step, TOUR.len())
                            .icon(Builtin::Compass)
                            .on_back(|s: &mut App, _| {
                                let d = st_mut(s);
                                d.tour_step = d.tour_step.saturating_sub(1);
                            })
                            .on_next(|s: &mut App, _| {
                                let d = st_mut(s);
                                if d.tour_step + 1 < TOUR.len() {
                                    d.tour_step += 1;
                                } else {
                                    d.tour_step = 0;
                                    say(s, "teaching-bubble", "Tour finished");
                                }
                            })
                            .on_dismiss(|s: &mut App, _| {
                                let d = st_mut(s);
                                d.tour_step = 0;
                                say(s, "teaching-bubble", "Tour dismissed");
                            })
                            .build(cx),
                    )
                    .child(note(s, cx, "teaching-bubble", "Tour running")),
            )
            .description("Steps with Back, Next and Done; the app keeps which step it is on.")
            .code(
                r#"TeachingBubble::new("tour", title, body)
    .step(s.step, 3)
    .icon(Builtin::Compass)
    .on_back(|s: &mut App, _| s.step -= 1)
    .on_next(|s: &mut App, _| s.step += 1)
    .on_dismiss(|s: &mut App, _| s.step = 0)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "teaching-bubble-tones",
                "Tones",
                demos(cx)
                    .child(
                        TeachingBubble::new(
                            "teaching-bubble-success",
                            "You are set up",
                            "Your first project is ready.",
                        )
                        .tone(Tone::Success)
                        .icon(Builtin::Check)
                        .next_label("Got it")
                        .build(cx),
                    )
                    .child(
                        TeachingBubble::new(
                            "teaching-bubble-warning",
                            "Unsaved drafts",
                            "Drafts older than a week are removed.",
                        )
                        .tone(Tone::Warning)
                        .icon(Builtin::Warning)
                        .next_label("Review")
                        .build(cx),
                    ),
            )
            .code(
                r#"TeachingBubble::new("tip", "You are set up", "Your first project is ready.")
    .tone(Tone::Success)
    .icon(Builtin::Check)
    .next_label("Got it")
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
