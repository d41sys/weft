//! Behaviour: focus that stays inside, arrow keys across a collection, words for tools only, and sounds.

use weft::{Align, Builtin, Cx, El, Role, col, icon, row, wrap_row};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, Card, CardStyle, FocusTrap, ListNav, OptionRow, RovingAxis,
    RovingFocus, RovingOutcome, Switch, Tag, Text, TextInk, Tone, TypeSize, UiSound, UiSounds,
    VisuallyHidden,
};

use super::staged;
use crate::App;
use crate::doc::{DocPage, Example, demos, note, readout, say};

/// The models of the Behaviour pages.
pub struct Behaviour {
    pub trapped: bool,
    pub trap_note: String,
    pub tool: usize,
    pub list: ListNav,
    pub picked: Option<usize>,
    pub sounds: UiSounds,
    pub wifi: bool,
}

impl Default for Behaviour {
    fn default() -> Behaviour {
        let mut list = ListNav::new();
        list.set(Some(0), ROWS.len());
        Behaviour {
            trapped: false,
            trap_note: String::new(),
            tool: 0,
            list,
            picked: None,
            sounds: UiSounds::new(),
            wifi: false,
        }
    }
}

pub fn focus_trap(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.behaviour;
    let inside = Card::new()
        .style(if st.trapped {
            CardStyle::Tone(Tone::Accent)
        } else {
            CardStyle::Sunken
        })
        .pad(t.spacing.s3)
        .child(
            col()
                .gap(t.spacing.s2)
                .child(
                    Text::new(if st.trapped {
                        "Tab and Shift+Tab stay in here. Escape lets go."
                    } else {
                        "The trap is off: Tab leaves as usual."
                    })
                    .build(cx),
                )
                .child(
                    row()
                        .gap(t.spacing.s2)
                        .child(
                            Button::new("focus-trap-a", "First")
                                .size(ButtonSize::Small)
                                .build(cx),
                        )
                        .child(
                            Button::new("focus-trap-b", "Second")
                                .size(ButtonSize::Small)
                                .build(cx),
                        )
                        .child(
                            Button::new("focus-trap-release", "Let go")
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_press(|s: &mut App, a| {
                                    let b = &mut s.motion_effects_theming.behaviour;
                                    b.trapped = false;
                                    b.trap_note = "Let go by the button".into();
                                    a.focus("focus-trap-start");
                                })
                                .build(cx),
                        ),
                ),
        )
        .build(cx);
    let trap = FocusTrap::new("focus-trap-demo", inside)
        .active(st.trapped)
        .on_escape(|s: &mut App, a| {
            let b = &mut s.motion_effects_theming.behaviour;
            b.trapped = false;
            b.trap_note = "Let go by Escape".into();
            a.focus("focus-trap-start");
        })
        .build();
    let note = if st.trap_note.is_empty() {
        if st.trapped { "Trapped" } else { "Off" }.to_string()
    } else {
        st.trap_note.clone()
    };
    DocPage::of("focus-trap")
        .example(
            Example::new(
                "focus-trap-basic",
                "Hold the focus",
                staged(
                    cx,
                    col()
                        .w_full()
                        .gap(t.spacing.s3)
                        .child(
                            Button::new("focus-trap-start", "Trap the focus")
                                .size(ButtonSize::Small)
                                .on_press(|s: &mut App, a| {
                                    let b = &mut s.motion_effects_theming.behaviour;
                                    b.trapped = true;
                                    b.trap_note = "Trapped".into();
                                    a.focus("focus-trap-a");
                                })
                                .build(cx),
                        )
                        .child(trap),
                    [readout(cx, "focus-trap-note", note)],
                ),
            )
            .description("Turn it on and Tab goes round the three buttons inside.")
            .code(
                r#"FocusTrap::new("trap", content)
    .active(s.trapped)
    .on_escape(|s: &mut App, a| {
        s.trapped = false;
        a.focus("opener");
    })
    .build()

// The handler that turns it on moves the focus in:
s.trapped = true;
a.focus("first");"#,
            )
            .note("The trap does not move the focus in; whoever turns it on does.")
            .note("Dialogs, sheets and popovers hold their focus already."),
        )
        .build(s, cx)
}

const TOOLS: [(&str, Builtin); 5] = [
    ("Bold", Builtin::PenLine),
    ("Link", Builtin::Link),
    ("Pin", Builtin::Pin),
    ("Lock", Builtin::Lock),
    ("Delete", Builtin::Trash),
];

const ROWS: [&str; 6] = ["Inbox", "Drafts", "Sent", "Archive", "Spam", "Trash"];

pub fn arrow_navigation(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.behaviour;
    // The fourth tool is disabled: the arrows step over it.
    let toolbar = wrap_row()
        .key("arrow-nav-toolbar")
        .role(Role::Toolbar)
        .gap(t.spacing.s1)
        .children(TOOLS.iter().enumerate().map(|(i, (name, glyph))| {
            Button::new(format!("arrow-nav-tool-{i}"), *name)
                .icon(*glyph)
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Ghost)
                .selected(i == st.tool)
                .disabled(i == 3)
                .on_press(move |s: &mut App, _| s.motion_effects_theming.behaviour.tool = i)
                .build(cx)
        }))
        .on_key_with(|s: &mut App, a, ev| {
            let b = &mut s.motion_effects_theming.behaviour;
            match RovingFocus::new(RovingAxis::Horizontal)
                .step(&ev.key, b.tool, TOOLS.len(), |i| i != 3)
            {
                RovingOutcome::Moved(i) => {
                    b.tool = i;
                    a.focus(format!("arrow-nav-tool-{i}"));
                    true
                }
                RovingOutcome::Ignored => false,
            }
        });
    let active = st.list.active();
    let list = col()
        .key("arrow-nav-list")
        .role(Role::ListBox)
        .w(260.0)
        .focusable()
        .radius(cx.theme().radii.medium)
        .focus_ring(cx.theme().colors.focus_ring)
        .children(ROWS.iter().enumerate().map(|(i, name)| {
            OptionRow::new(format!("arrow-nav-row-{i}"), *name)
                .highlighted(active == Some(i))
                .selected(st.picked == Some(i))
                .disabled(i == 4)
                .on_press(move |s: &mut App, _| {
                    let b = &mut s.motion_effects_theming.behaviour;
                    b.list.set(Some(i), ROWS.len());
                    b.picked = Some(i);
                })
                .build(cx)
        }))
        .on_key(|s: &mut App, ev| {
            let b = &mut s.motion_effects_theming.behaviour;
            if ev.key == "Enter" {
                b.picked = b.list.active();
                return b.picked.is_some();
            }
            b.list.handle_key(&ev.key, ROWS.len(), |i| i != 4)
        });
    let list_note = format!(
        "Highlighted {}, picked {}",
        active.map_or("none", |i| ROWS[i]),
        st.picked.map_or("none", |i| ROWS[i])
    );
    DocPage::of("arrow-navigation")
        .example(
            Example::new(
                "arrow-nav-roving",
                "RovingFocus: a toolbar",
                staged(
                    cx,
                    toolbar,
                    [readout(
                        cx,
                        "arrow-nav-tool-note",
                        format!("Current tool: {}", TOOLS[st.tool].0),
                    )],
                ),
            )
            .description("Left and Right move the focus, Home and End jump, and the disabled tool is skipped.")
            .code(
                r#"row()
    .children(tools)
    .on_key_with(|s: &mut App, a, ev| {
        match RovingFocus::new(RovingAxis::Horizontal).step(&ev.key, s.tool, 5, |i| i != 3) {
            RovingOutcome::Moved(i) => {
                s.tool = i;
                a.focus(format!("tool-{i}"));
                true
            }
            RovingOutcome::Ignored => false,
        }
    })"#,
            )
            .note("It wraps round at the ends; wrap(false) stops there."),
        )
        .example(
            Example::new(
                "arrow-nav-list-nav",
                "ListNav: a highlighted row",
                staged(cx, list, [readout(cx, "arrow-nav-list-note", list_note)]),
            )
            .description("The focus stays on the list; Up and Down move the highlight, Enter picks.")
            .code(
                r#"col()
    .focusable()
    .children(rows.map(|(i, row)| OptionRow::new(key, row).highlighted(s.nav.active() == Some(i)).build(cx)))
    .on_key(|s: &mut App, ev| s.nav.handle_key(&ev.key, rows.len(), |i| i != 4))"#,
            )
            .note("This is how menus, comboboxes and the command palette keep their highlight."),
        )
        .build(s, cx)
}

pub fn visually_hidden(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let inbox = row()
        .key("visually-hidden-inbox")
        .align(Align::Center)
        .gap(t.spacing.s2)
        .child(
            icon(Builtin::Mail)
                .size(18.0)
                .color(t.colors.text_body)
                .el(),
        )
        .child(Tag::new("3").tone(Tone::Accent).build(cx))
        .child(
            VisuallyHidden::new(
                "visually-hidden-words",
                Text::new("3 unread messages")
                    .build(cx)
                    .key("visually-hidden-words-text"),
            )
            .build(cx),
        );
    // The link comes after the card so it draws over it once shown.
    let skip = col()
        .w_full()
        .child(
            Card::new()
                .style(CardStyle::Sunken)
                .pad(t.spacing.s3)
                .child(
                    Text::new("Focus the hidden link with Tab and it appears at the top left.")
                        .ink(TextInk::Muted)
                        .size(TypeSize::Sm)
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            VisuallyHidden::new(
                "visually-hidden-skip",
                Button::new("visually-hidden-skip-link", "Skip to content")
                    .size(ButtonSize::Small)
                    .build(cx),
            )
            .show_on_focus(true)
            .build(cx),
        );
    DocPage::of("visually-hidden")
        .example(
            Example::new("visually-hidden-text", "Words for tools only", inbox)
                .description("The eye sees an icon and a 3; a screen reader hears \"3 unread messages\".")
                .code(
                    r#"row()
    .child(icon(Builtin::Mail))
    .child(Tag::new("3").tone(Tone::Accent).build(cx))
    .child(VisuallyHidden::text("unread", "3 unread messages").build(cx))

// The same, with any content:
VisuallyHidden::new("unread", Text::new("3 unread messages").build(cx)).build(cx)"#,
                )
                .note("It takes no room and is not drawn, but is in the tree tools read."),
        )
        .example(
            Example::new("visually-hidden-skip-link-example", "A skip link", skip)
                .description("show_on_focus draws it while the focus is in it.")
                .code(
                    r#"VisuallyHidden::new("skip", Button::new("skip-link", "Skip to content").build(cx))
    .show_on_focus(true)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

/// Every sound, with the key and the label of the button that plays it.
const SOUNDS: [(UiSound, &str, &str); UiSound::ALL.len()] = [
    (UiSound::Tap, "sounds-tap", "Tap"),
    (UiSound::Hover, "sounds-hover", "Hover"),
    (UiSound::Key, "sounds-key", "Key"),
    (UiSound::ToggleOn, "sounds-toggle-on", "Toggle on"),
    (UiSound::ToggleOff, "sounds-toggle-off", "Toggle off"),
    (UiSound::Pop, "sounds-pop", "Pop"),
    (UiSound::Open, "sounds-open", "Open"),
    (UiSound::Close, "sounds-close", "Close"),
    (UiSound::Move, "sounds-move", "Move"),
    (UiSound::Send, "sounds-send", "Send"),
    (UiSound::Receive, "sounds-receive", "Receive"),
    (UiSound::Notify, "sounds-notify", "Notify"),
    (UiSound::Success, "sounds-success", "Success"),
    (UiSound::Error, "sounds-error", "Error"),
    (UiSound::Delete, "sounds-delete", "Delete"),
    (UiSound::Celebrate, "sounds-celebrate", "Celebrate"),
];

pub fn sounds(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.behaviour;
    let buttons = demos(cx).children(SOUNDS.map(|(sound, key, label)| {
        Button::new(key, label)
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Secondary)
            .on_press(move |s: &mut App, a| {
                let sounds = &s.motion_effects_theming.behaviour.sounds;
                sounds.play(sound, a);
                let muted = sounds.is_muted();
                say(
                    s,
                    "sounds",
                    if muted {
                        format!("{label} is muted")
                    } else {
                        format!("Played {label}")
                    },
                );
            })
            .build(cx)
    }));
    let mute = Switch::new("sounds-mute", "Mute")
        .on(st.sounds.is_muted())
        .on_change(|s: &mut App, _, on| {
            s.motion_effects_theming.behaviour.sounds.set_muted(on);
        })
        .build(cx);
    let wifi = Switch::new("sounds-wifi", "Wi-Fi")
        .on(st.wifi)
        .on_change(|s: &mut App, a, on| {
            let b = &mut s.motion_effects_theming.behaviour;
            b.wifi = on;
            b.sounds.play(
                if on {
                    UiSound::ToggleOn
                } else {
                    UiSound::ToggleOff
                },
                a,
            );
        })
        .build(cx);
    DocPage::of("sounds")
        .example(
            Example::new(
                "sounds-all",
                "The set",
                staged(cx, buttons, [mute, note(s, cx, "sounds", "Press one to hear it")]),
            )
            .description("Sixteen sounds that come with the kit.")
            .code(
                r#"// Once, in the app's state:
sounds: UiSounds::new(),

Button::new("save", "Save")
    .on_press(|s: &mut App, a| s.sounds.play(UiSound::Success, a))
    .build(cx)

s.sounds.set_muted(true);"#,
            )
            .note("No part of the kit plays a sound by itself. Give the person a way to turn them off.")
            .note("with(UiSound::Tap, Sound::from_file(path)) puts a sound of the app's own in place of one."),
        )
        .example(
            Example::new("sounds-switch", "On a control", demos(cx).child(wifi))
                .description("The switch says which way it went.")
                .code(
                    r#"Switch::new("wifi", "Wi-Fi")
    .on(s.wifi)
    .on_change(|s: &mut App, a, on| {
        s.wifi = on;
        s.sounds.play(if on { UiSound::ToggleOn } else { UiSound::ToggleOff }, a);
    })
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}
