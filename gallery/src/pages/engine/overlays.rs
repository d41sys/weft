//! Overlays: a popover placed against its anchor that flips to fit the window, a menu with its
//! shortcuts in the right column, a select, and tooltips that wait for the pointer.

use weft::{
    Cross, Cx, MenuItem, Placement, Role, SelectState, Side, col, context_menu, el, list, menu,
    overlay, row, select, text, text_field,
};

use super::parts::{Kind, View, button, caption, input, section, tag};
use crate::App;

/// The options of the select.
const FRUIT: [&str; 5] = ["Apple", "Banana", "Cherry", "Damson", "Elderberry"];

/// The popover of the page: a short dialog against the button `anchor`, closed by Escape, a
/// press outside, or its own button.
fn popover(cx: &Cx, anchor: &str, title: &str) -> View {
    let t = cx.theme();
    let c = &t.colors;
    overlay()
        .key("popover")
        .role(Role::Dialog)
        .label(title)
        .anchor(anchor)
        .placement(Placement::default().side(Side::Bottom).cross(Cross::Start))
        .on_dismiss(|s: &mut App| s.engine.popover = None)
        .w(260.0)
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(c.overlay)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .shadow(t.shadows.high)
        .child(
            text(title)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        )
        .child(
            text("It is drawn above everything, on the side of its anchor that has room.")
                .font_size(t.text.sm.size)
                .color(c.text_body),
        )
        .child(button(
            cx,
            "popover-close",
            "Close",
            Kind::Secondary,
            false,
            |s, _| s.engine.popover = None,
        ))
}

fn popovers(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let mut below = button(cx, "pop-top", "Below", Kind::Primary, false, |s, _| {
        s.engine.popover = Some("pop-top");
    });
    if s.engine.popover == Some("pop-top") {
        below = below.child(popover(cx, "pop-top", "Placed below"));
    }
    section(
        t,
        "Popover",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(below)
                    .child(caption(
                        t,
                        "Escape or a press outside closes it; the focus goes in and comes back.",
                    ))
                    .align(weft::Align::Center),
            )
            .child(caption(
                t,
                "The button at the bottom of the page has no room below it: its popover goes above.",
            )),
    )
}

fn menus(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let mut actions = button(
        cx,
        "menu-open",
        "Actions",
        Kind::Secondary,
        false,
        |s, _| {
            s.engine.menu_open = true;
        },
    )
    .expanded(s.engine.menu_open);
    if s.engine.menu_open {
        let say = |what: &'static str| move |s: &mut App| s.engine.last = what.to_string();
        actions = actions.child(menu(
            cx,
            "menu",
            "menu-open",
            vec![
                MenuItem::new("New")
                    .shortcut(cx, "new")
                    .on_press(say("New")),
                MenuItem::new("Open…")
                    .shortcut(cx, "open")
                    .on_press(say("Open")),
                MenuItem::new("Show grid")
                    .shortcut(cx, "grid")
                    .checked(s.engine.grid)
                    .on_press(|s: &mut App| s.engine.grid = !s.engine.grid),
                MenuItem::separator(),
                MenuItem::new("Delete").disabled(true),
                MenuItem::new("Quit").on_press(say("Quit")),
                MenuItem::new("Share").submenu(vec![
                    MenuItem::new("Mail").on_press(say("Mail")),
                    MenuItem::new("Messages").on_press(say("Messages")),
                    MenuItem::new("Copy Link").on_press(say("Copy Link")),
                ]),
            ],
            |s: &mut App| s.engine.menu_open = false,
        ));
    }
    let fruit = select(
        cx,
        "fruit",
        "Pick a fruit",
        FRUIT,
        SelectState::new(s.engine.fruit, s.engine.fruit_open),
        |s: &mut App, open| s.engine.fruit_open = open,
        |s: &mut App, i| s.engine.fruit = Some(i),
    )
    .w(200.0);
    section(
        t,
        "Menu and select",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(weft::Align::Center)
                    .child(actions)
                    .child(fruit)
                    .child(
                        text(format!(
                            "Last: {}",
                            if s.engine.last.is_empty() {
                                "nothing"
                            } else {
                                &s.engine.last
                            }
                        ))
                        .key("last")
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_muted),
                    ),
            )
            .child(caption(
                t,
                "Arrow keys, Home and End move through the items, a letter finds one by its first \
                 letters, Enter presses it. The chords are those of the app's shortcuts.",
            )),
    )
}

/// The menu of an element at the pointer: a right click, Ctrl+click, the Menu key or Shift+F10 on
/// the message; a field has one by itself.
fn context(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let mut message = col()
        .key("ctx-message")
        .focusable()
        .pad(t.spacing.s3)
        .gap(t.spacing.s1)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .on_context_menu(|s: &mut App, ev| s.engine.context = Some(ev.at))
        .child(
            text("Right-click this message")
                .font_size(t.text.sm.size)
                .color(c.text_body),
        )
        .child(tag(t, "or Ctrl+click, or focus it and press the Menu key"));
    if let Some(at) = s.engine.context {
        let say = |what: &'static str| move |s: &mut App| s.engine.context_last = what.to_string();
        message = message.child(context_menu(
            cx,
            "ctx-menu",
            at,
            vec![
                MenuItem::new("Reply").on_press(say("Reply")),
                MenuItem::new("Copy text").on_press(say("Copy text")),
                MenuItem::separator(),
                MenuItem::new("Delete").on_press(say("Delete")),
            ],
            |s: &mut App| s.engine.context = None,
        ));
    }
    section(
        t,
        "Context menu",
        col()
            .gap(t.spacing.s3)
            .child(message)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(weft::Align::Center)
                    .child(
                        input(
                            t,
                            text_field("ctx-field")
                                .value(&s.engine.context_field)
                                .on_change(|s: &mut App, _, v| {
                                    s.engine.context_field = v.to_string()
                                }),
                        )
                        .w(180.0),
                    )
                    .child(
                        text(if s.engine.context_last.is_empty() {
                            "Last: nothing".to_string()
                        } else {
                            format!("Last: {}", s.engine.context_last)
                        })
                        .key("ctx-last")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                    ),
            )
            .child(caption(
                t,
                "A field has Cut, Copy, Paste and Select All unless the app gives it a menu.",
            )),
    )
}

fn tooltips(cx: &Cx) -> View {
    let t = cx.theme();
    let quiet = |key: &str, label: &str| button(cx, key, label, Kind::Quiet, false, |_, _| {});
    section(
        t,
        "Tooltips",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(quiet("tip-save", "Save").tooltip("Saves the document"))
                    .child(quiet("tip-share", "Share").tooltip("Sends a link to the document"))
                    .child(
                        button(cx, "tip-off", "Publish", Kind::Quiet, true, |_, _| {})
                            .tooltip("Publishing is off until the document has a title."),
                    ),
            )
            .child(
                row().child(
                quiet("tip-long", "Why?")
                    .tooltip(
                        "A tooltip wraps at the most width it is given, so a longer explanation \
                         stays a short block by its element instead of one line across the window.",
                    )
                    .tooltip_max_width(220.0),
            ),
            )
            .child(caption(
                t,
                "Rest the pointer on a button for half a second, a disabled one too. A press or a \
                 key hides the tip; under reduced motion it does not fade.",
            )),
    )
}

/// A short list whose rows have a menu: it opens from a row, over the card and the page, and
/// is not cut by the view that scrolls the rows.
fn in_a_list(cx: &Cx) -> View {
    let t = cx.theme();
    section(
        t,
        "In a list",
        col()
            .gap(t.spacing.s3)
            .child(
                col()
                    .key("conversations")
                    .h(96.0)
                    .pad_xy(8.0, 0.0)
                    .scroll_y()
                    .child(list(
                        "conversations-rows",
                        12,
                        |i| i,
                        |s: &App, cx: &Cx, i| {
                            let t = cx.theme();
                            let key = format!("row-more-{i}");
                            let mut more =
                                button(cx, &key, "...", Kind::Quiet, false, move |s, _| {
                                    s.engine.row_menu = Some(i);
                                })
                                .tooltip("More");
                            if s.engine.row_menu == Some(i) {
                                more = more.child(menu(
                                    cx,
                                    "row-menu",
                                    key.clone(),
                                    vec![
                                        MenuItem::new("Rename"),
                                        MenuItem::new("Duplicate"),
                                        MenuItem::new("Delete"),
                                    ],
                                    |s: &mut App| s.engine.row_menu = None,
                                ));
                            }
                            row()
                                .h(32.0)
                                .align(weft::Align::Center)
                                .child(
                                    text(format!("Conversation {i}"))
                                        .font_size(t.text.sm.size)
                                        .color(t.colors.text_body)
                                        .grow(1.0),
                                )
                                .child(more)
                        },
                    )),
            )
            .child(caption(
                t,
                "A menu opened from a row of a list is drawn over the list, not cut by it.",
            )),
    )
}

pub fn overlays(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let mut bottom = button(cx, "pop-bottom", "Above", Kind::Primary, false, |s, _| {
        s.engine.popover = Some("pop-bottom");
    });
    if s.engine.popover == Some("pop-bottom") {
        bottom = bottom.child(popover(cx, "pop-bottom", "Placed above"));
    }
    col()
        .grow(1.0)
        .gap(t.spacing.s4)
        .child(popovers(s, cx))
        .child(
            row()
                .gap(t.spacing.s4)
                .align(weft::Align::Start)
                .child(menus(s, cx).grow(1.0))
                .child(context(s, cx).grow(1.0)),
        )
        .child(
            row()
                .gap(t.spacing.s4)
                .child(tooltips(cx).grow(1.0))
                .child(in_a_list(cx).grow(1.0)),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .gap(t.spacing.s3)
                .child(bottom)
                .child(tag(t, "at the bottom of the window")),
        )
}
