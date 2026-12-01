//! Overlays: a popover placed against its anchor that flips to fit the window, a menu with its
//! shortcuts in the right column, a select, and tooltips that wait for the pointer.

use weft::{
    Cross, Cx, MenuItem, Placement, Role, Side, Theme, col, el, menu, overlay, row, select, text,
};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, section, tag};

/// The options of the select.
const FRUIT: [&str; 5] = ["Apple", "Banana", "Cherry", "Damson", "Elderberry"];

/// The popover of the page: a short dialog against the button `anchor`, closed by Escape, a
/// press outside, or its own button.
fn popover(t: &Theme, anchor: &str, title: &str) -> View {
    let c = &t.colors;
    overlay()
        .key("popover")
        .role(Role::Dialog)
        .label(title)
        .anchor(anchor)
        .placement(Placement::default().side(Side::Bottom).cross(Cross::Start))
        .on_dismiss(|s: &mut Gallery| s.popover = None)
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
            t,
            "popover-close",
            "Close",
            Kind::Secondary,
            false,
            |s, _| s.popover = None,
        ))
}

fn popovers(s: &Gallery, t: &Theme) -> View {
    let mut below = button(t, "pop-top", "Below", Kind::Primary, false, |s, _| {
        s.popover = Some("pop-top");
    });
    if s.popover == Some("pop-top") {
        below = below.child(popover(t, "pop-top", "Placed below"));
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

fn menus(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let mut actions = button(t, "menu-open", "Actions", Kind::Secondary, false, |s, _| {
        s.menu_open = true;
    })
    .expanded(s.menu_open);
    if s.menu_open {
        let say = |what: &'static str| move |s: &mut Gallery| s.last = what.to_string();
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
                    .checked(s.grid)
                    .on_press(|s: &mut Gallery| s.grid = !s.grid),
                MenuItem::separator(),
                MenuItem::new("Delete").disabled(true),
                MenuItem::new("Quit").on_press(say("Quit")),
            ],
            |s: &mut Gallery| s.menu_open = false,
        ));
    }
    let fruit = select(
        cx,
        "fruit",
        "Pick a fruit",
        &FRUIT,
        s.fruit,
        s.fruit_open,
        |s: &mut Gallery, open| s.fruit_open = open,
        |s: &mut Gallery, i| s.fruit = Some(i),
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
                            if s.last.is_empty() {
                                "nothing"
                            } else {
                                &s.last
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

fn tooltips(t: &Theme) -> View {
    let quiet = |key: &str, label: &str| button(t, key, label, Kind::Quiet, false, |_, _| {});
    section(
        t,
        "Tooltips",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(quiet("tip-save", "Save").tooltip("Saves the document"))
                    .child(quiet("tip-share", "Share").tooltip("Sends a link to the document")),
            )
            .child(caption(
                t,
                "Rest the pointer on a button for half a second. A press or a key hides the tip; \
                 under reduced motion it does not fade.",
            )),
    )
}

pub fn overlays(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let mut bottom = button(t, "pop-bottom", "Above", Kind::Primary, false, |s, _| {
        s.popover = Some("pop-bottom");
    });
    if s.popover == Some("pop-bottom") {
        bottom = bottom.child(popover(t, "pop-bottom", "Placed above"));
    }
    col()
        .grow(1.0)
        .gap(t.spacing.s4)
        .child(popovers(s, t))
        .child(menus(s, cx))
        .child(tooltips(t))
        .child(el().grow(1.0))
        .child(
            row()
                .gap(t.spacing.s3)
                .child(bottom)
                .child(tag(t, "at the bottom of the window")),
        )
}
