//! WAI-ARIA relations (`labelled_by`, `described_by`, `describe`) and decorative `a11y_hidden`
//! across `Field`, `Dialog`, `Sheet`, `Popover`, and `WindowTitlebar`.

use crate::common;

use common::{has, list, node};
use serde_json::Value;
use weft::{Cx, El, Role, Runtime, col, el, text, text_field};
use weft_kit::{Dialog, Edge, Field, Popover, Sheet, WindowTitlebar};

fn find_key(n: &Value, key: &str) -> Option<Value> {
    if n["key"] == key {
        return Some(n.clone());
    }
    n["children"]
        .as_array()?
        .iter()
        .find_map(|c| find_key(c, key))
}

fn count_hidden(n: &Value) -> usize {
    let self_hidden = usize::from(has(n, "hidden"));
    let child_hidden: usize = n["children"]
        .as_array()
        .map(|kids| kids.iter().map(count_hidden).sum())
        .unwrap_or(0);
    self_hidden + child_hidden
}

// ---- Field ----

struct FieldUi {
    error: Option<&'static str>,
    required: bool,
    with_help: bool,
}

fn field_view(s: &FieldUi, cx: &Cx) -> El<FieldUi> {
    let mut field = Field::new(
        "email-field",
        "Email address",
        text_field("email-input").w(240.0).pad(6.0),
    )
    .error(s.error)
    .required(s.required);
    if s.with_help {
        field = field.help("We never share your email.");
    }
    col().key("root").w(400.0).child(field.build(cx))
}

#[test]
fn field_wires_group_label_relations_and_hidden_required_dot_with_help() {
    let mut rt = Runtime::new(
        FieldUi {
            error: None,
            required: true,
            with_help: true,
        },
        field_view,
        (480.0, 320.0),
        1.0,
        false,
    );

    let group = node(&mut rt, "email-field");
    assert_eq!(group["role"], "group");
    assert_eq!(group["name"], "Email address");
    assert_eq!(
        count_hidden(&group),
        1,
        "required dot must be marked a11y_hidden(true)"
    );

    let label = node(&mut rt, "email-field:label");
    assert_eq!(label["name"], "Email address");

    let control = node(&mut rt, "email-input");
    assert_eq!(control["name"], "Email address");
    assert_eq!(control["description"], "We never share your email.");
    assert_eq!(list(&control, "labelled_by"), ["email-field:label"]);
    assert_eq!(list(&control, "described_by"), ["email-field:help"]);
    assert!(has(&control, "required"));
}

#[test]
fn field_switches_described_by_to_error_and_omits_hidden_dot_when_optional() {
    let mut rt = Runtime::new(
        FieldUi {
            error: Some("Enter a valid email."),
            required: false,
            with_help: true,
        },
        field_view,
        (480.0, 320.0),
        1.0,
        false,
    );

    let group = node(&mut rt, "email-field");
    assert_eq!(group["name"], "Email address");
    assert_eq!(
        count_hidden(&group),
        0,
        "optional field renders no hidden required dot"
    );

    let control = node(&mut rt, "email-input");
    assert_eq!(control["description"], "Enter a valid email.");
    assert_eq!(list(&control, "labelled_by"), ["email-field:label"]);
    assert_eq!(list(&control, "described_by"), ["email-field:error"]);
    assert!(has(&control, "invalid"));
    assert!(!has(&control, "required"));
}

#[test]
fn field_without_help_or_error_omits_described_by() {
    let mut rt = Runtime::new(
        FieldUi {
            error: None,
            required: false,
            with_help: false,
        },
        field_view,
        (480.0, 320.0),
        1.0,
        false,
    );

    let control = node(&mut rt, "email-input");
    assert_eq!(list(&control, "labelled_by"), ["email-field:label"]);
    assert!(list(&control, "described_by").is_empty());
    assert!(control.get("description").is_none());
}

// ---- Dialog & Sheet ----

struct OverlayUi {
    kind: OverlayKind,
    description: Option<&'static str>,
}

enum OverlayKind {
    Dialog,
    Sheet,
}

fn overlay_view(s: &OverlayUi, cx: &Cx) -> El<OverlayUi> {
    let mut root = col().key("root").size(640.0, 480.0).child(text("Page"));
    let [dim, panel] = match s.kind {
        OverlayKind::Dialog => {
            let mut d = Dialog::new("confirm-dlg", "Delete project?")
                .child(text("Body"))
                .on_dismiss(|_, _| {});
            if let Some(desc) = s.description {
                d = d.description(desc);
            }
            d.build(cx)
        }
        OverlayKind::Sheet => {
            let mut sh = Sheet::new("details-sheet", "Project details", Edge::Right)
                .child(text("Body"))
                .on_dismiss(|_, _| {});
            if let Some(desc) = s.description {
                sh = sh.description(desc);
            }
            sh.build(cx)
        }
    };
    root = root.child(dim).child(panel);
    root
}

#[test]
fn dialog_wires_labelled_by_and_described_by() {
    let mut rt = Runtime::new(
        OverlayUi {
            kind: OverlayKind::Dialog,
            description: Some("This permanently removes all files."),
        },
        overlay_view,
        (640.0, 480.0),
        1.0,
        false,
    );

    let dlg = node(&mut rt, "confirm-dlg");
    assert_eq!(dlg["role"], "dialog");
    assert_eq!(dlg["name"], "Delete project?");
    assert_eq!(dlg["description"], "This permanently removes all files.");
    assert_eq!(list(&dlg, "labelled_by"), ["confirm-dlg:title"]);
    assert_eq!(list(&dlg, "described_by"), ["confirm-dlg:description"]);

    let desc = node(&mut rt, "confirm-dlg:description");
    assert_eq!(desc["name"], "This permanently removes all files.");
}

#[test]
fn dialog_without_description_omits_described_by() {
    let mut rt = Runtime::new(
        OverlayUi {
            kind: OverlayKind::Dialog,
            description: None,
        },
        overlay_view,
        (640.0, 480.0),
        1.0,
        false,
    );

    let dlg = node(&mut rt, "confirm-dlg");
    assert_eq!(list(&dlg, "labelled_by"), ["confirm-dlg:title"]);
    assert!(list(&dlg, "described_by").is_empty());
    assert!(dlg.get("description").is_none());

    let tree = rt.a11y_json().expect("a11y tree");
    assert!(find_key(&tree, "confirm-dlg:description").is_none());
}

#[test]
fn sheet_wires_labelled_by_and_described_by() {
    let mut rt = Runtime::new(
        OverlayUi {
            kind: OverlayKind::Sheet,
            description: Some("Inspect settings and permissions."),
        },
        overlay_view,
        (640.0, 480.0),
        1.0,
        false,
    );

    let sheet = node(&mut rt, "details-sheet");
    assert_eq!(sheet["role"], "dialog");
    assert_eq!(sheet["name"], "Project details");
    assert_eq!(sheet["description"], "Inspect settings and permissions.");
    assert_eq!(list(&sheet, "labelled_by"), ["details-sheet:title"]);
    assert_eq!(list(&sheet, "described_by"), ["details-sheet:description"]);

    let desc = node(&mut rt, "details-sheet:description");
    assert_eq!(desc["name"], "Inspect settings and permissions.");
}

// ---- Popover ----

struct PopoverUi {
    description: Option<&'static str>,
}

fn popover_view(s: &PopoverUi, cx: &Cx) -> El<PopoverUi> {
    let mut pop = Popover::new("share-pop", "share-btn", "Share document")
        .child(text("Link copied"))
        .on_dismiss(|_, _| {});
    if let Some(desc) = s.description {
        pop = pop.description(desc);
    }
    col()
        .key("root")
        .size(640.0, 480.0)
        .child(
            el().key("share-btn")
                .role(Role::Button)
                .label("Share")
                .focusable()
                .size(80.0, 32.0)
                .on_press(|_: &mut PopoverUi| {}),
        )
        .child(pop.build(cx))
}

#[test]
fn popover_wires_labelled_by_and_described_by() {
    let mut rt = Runtime::new(
        PopoverUi {
            description: Some("Anyone with the link can view."),
        },
        popover_view,
        (640.0, 480.0),
        1.0,
        false,
    );

    let pop = node(&mut rt, "share-pop");
    assert_eq!(pop["role"], "dialog");
    assert_eq!(pop["name"], "Share document");
    assert_eq!(pop["description"], "Anyone with the link can view.");
    assert_eq!(list(&pop, "labelled_by"), ["share-pop:title"]);
    assert_eq!(list(&pop, "described_by"), ["share-pop:description"]);

    let desc = node(&mut rt, "share-pop:description");
    assert_eq!(desc["name"], "Anyone with the link can view.");
}

#[test]
fn popover_without_description_omits_described_by() {
    let mut rt = Runtime::new(
        PopoverUi { description: None },
        popover_view,
        (640.0, 480.0),
        1.0,
        false,
    );

    let pop = node(&mut rt, "share-pop");
    assert_eq!(list(&pop, "labelled_by"), ["share-pop:title"]);
    assert!(list(&pop, "described_by").is_empty());
    assert!(pop.get("description").is_none());

    let tree = rt.a11y_json().expect("a11y tree");
    assert!(find_key(&tree, "share-pop:description").is_none());
}

// ---- WindowTitlebar ----

struct TitlebarUi {
    subtitle: Option<&'static str>,
}

fn titlebar_view(s: &TitlebarUi, cx: &Cx) -> El<TitlebarUi> {
    let mut bar = WindowTitlebar::new("win-bar", "Weft Studio");
    if let Some(sub) = s.subtitle {
        bar = bar.subtitle(sub);
    }
    col().key("root").size(640.0, 120.0).child(bar.build(cx))
}

#[test]
fn titlebar_describes_banner_when_subtitle_is_set() {
    let mut rt = Runtime::new(
        TitlebarUi {
            subtitle: Some("workspace · main"),
        },
        titlebar_view,
        (640.0, 120.0),
        1.0,
        false,
    );

    let bar = node(&mut rt, "win-bar");
    assert_eq!(bar["role"], "banner");
    assert_eq!(bar["name"], "Weft Studio");
    assert_eq!(bar["description"], "workspace · main");
}

#[test]
fn titlebar_without_subtitle_omits_description() {
    let mut rt = Runtime::new(
        TitlebarUi { subtitle: None },
        titlebar_view,
        (640.0, 120.0),
        1.0,
        false,
    );

    let bar = node(&mut rt, "win-bar");
    assert_eq!(bar["role"], "banner");
    assert_eq!(bar["name"], "Weft Studio");
    assert!(bar.get("description").is_none());
}

#[test]
fn titlebar_moves_the_window_only_where_it_is_the_windows_own() {
    use weft::script::{Options, run};
    let app = |full_size: bool| {
        let view = |_: &TitlebarUi, cx: &Cx| {
            WindowTitlebar::new("win-bar", "Weft Studio")
                .trailing(el().key("tool").size(32.0, 32.0).on_press(|_| {}))
                .build(cx)
        };
        let mut rt = Runtime::new(
            TitlebarUi { subtitle: None },
            view,
            (640.0, 120.0),
            1.0,
            false,
        );
        if full_size {
            rt.set_window_options(weft::WindowOptions::default().full_size_content());
        }
        rt
    };
    let check = |mut rt: Runtime<TitlebarUi>, script: &str| {
        run(&mut rt, script, &Options::new("titlebar", ".")).unwrap();
    };
    // The free bar and the title move the window, down to its last px; a control on it does not.
    check(
        app(true),
        "expect-titlebar 400 40 yes\nexpect-titlebar 110 22 yes\nexpect-titlebar 620 22 no\n",
    );
    // In a window with a title bar of the system's, that one moves it.
    check(app(false), "expect-titlebar 400 22 no\n");
}

// ---- Idle 0 Hz settle ----

#[test]
fn field_overlays_and_titlebar_settle_to_zero_hz_idle() {
    let mut field_rt = Runtime::new(
        FieldUi {
            error: None,
            required: true,
            with_help: true,
        },
        field_view,
        (480.0, 320.0),
        1.0,
        false,
    );
    field_rt.frame();
    assert!(!field_rt.is_animating(), "Field must idle at 0 Hz");

    let mut dlg_rt = Runtime::new(
        OverlayUi {
            kind: OverlayKind::Dialog,
            description: Some("Settle check."),
        },
        overlay_view,
        (640.0, 480.0),
        1.0,
        false,
    );
    for _ in 0..120 {
        dlg_rt.advance(1.0 / 60.0);
    }
    dlg_rt.frame();
    assert!(!dlg_rt.is_animating(), "Dialog must settle to 0 Hz idle");

    let mut sheet_rt = Runtime::new(
        OverlayUi {
            kind: OverlayKind::Sheet,
            description: Some("Settle check."),
        },
        overlay_view,
        (640.0, 480.0),
        1.0,
        false,
    );
    for _ in 0..120 {
        sheet_rt.advance(1.0 / 60.0);
    }
    sheet_rt.frame();
    assert!(!sheet_rt.is_animating(), "Sheet must settle to 0 Hz idle");

    let mut pop_rt = Runtime::new(
        PopoverUi {
            description: Some("Settle check."),
        },
        popover_view,
        (640.0, 480.0),
        1.0,
        false,
    );
    for _ in 0..120 {
        pop_rt.advance(1.0 / 60.0);
    }
    pop_rt.frame();
    assert!(!pop_rt.is_animating(), "Popover must settle to 0 Hz idle");

    let mut bar_rt = Runtime::new(
        TitlebarUi {
            subtitle: Some("workspace · main"),
        },
        titlebar_view,
        (640.0, 120.0),
        1.0,
        false,
    );
    bar_rt.frame();
    assert!(!bar_rt.is_animating(), "WindowTitlebar must idle at 0 Hz");
}
