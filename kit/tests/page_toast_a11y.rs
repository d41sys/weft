//! WAI-ARIA 1.2 semantics and keyboard ergonomics for `Page`, `ContextualSaveBar`,
//! `ToastStack`, and `Pagination`.

#![forbid(unsafe_code)]

mod common;

use common::{focused, has, key, node};
use serde_json::Value;
use weft::{Cx, El, KeyEvent, Runtime, col};
use weft_kit::{Button, ContextualSaveBar, Page, Pagination, Toast, ToastStack, Toasts, Tone};

struct Ui {
    page_desc: Option<&'static str>,
    dirty: bool,
    saving: bool,
    discards: u32,
    saves: u32,
    toasts: Toasts,
    page_num: usize,
}

impl Ui {
    fn new() -> Self {
        Self {
            page_desc: Some("Manage workspace preferences."),
            dirty: true,
            saving: false,
            discards: 0,
            saves: 0,
            toasts: Toasts::new(3),
            page_num: 5,
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut page = Page::new("pg", "Settings")
        .tool(Button::new("tool-a", "Export").build(cx))
        .tool(
            Button::new("tool-disabled", "Locked")
                .disabled(true)
                .build(cx),
        )
        .tool(Button::new("tool-b", "Share").build(cx))
        .child(
            ContextualSaveBar::new("sb", s.dirty)
                .message("Unsaved changes")
                .saving(s.saving)
                .on_discard(|s: &mut Ui, _| s.discards += 1)
                .on_save(|s: &mut Ui, _| s.saves += 1)
                .build(cx),
        )
        .child(
            Pagination::new("pager", s.page_num, 20)
                .on_change(|s: &mut Ui, _, n| s.page_num = n)
                .build(cx),
        );
    if let Some(desc) = s.page_desc {
        page = page.description(desc);
    }

    col()
        .key("root")
        .w(800.0)
        .h(600.0)
        .child(page.build(cx))
        .child(
            ToastStack::new(
                "toasts",
                "Notifications",
                "Close",
                &s.toasts,
                |s: &mut Ui| &mut s.toasts,
            )
            .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (800.0, 600.0), 1.0, false);
    rt.advance(1.0);
    rt
}

fn collect_nodes<'a>(root: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(root);
    if let Some(children) = root["children"].as_array() {
        for child in children {
            collect_nodes(child, out);
        }
    }
}

// ---- Page ----

#[test]
fn page_title_is_heading_level_one_and_region_exposes_description() {
    let mut rt = runtime();
    let title = node(&mut rt, "pg:title");
    assert_eq!(title["role"], "heading");
    assert_eq!(title["level"].as_u64(), Some(1));

    let region = node(&mut rt, "pg");
    assert_eq!(region["role"], "region");
    assert_eq!(region["name"], "Settings");
    assert_eq!(region["description"], "Manage workspace preferences.");

    rt.update(|s, _| s.page_desc = None);
    rt.advance(0.0);
    let plain = node(&mut rt, "pg");
    assert!(plain["description"].is_null());
}

#[test]
fn page_toolbar_supports_horizontal_arrow_navigation() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "pg:tools")["role"], "toolbar");
    assert!(rt.focus("tool-a"));
    key(&mut rt, "ArrowRight");
    assert_eq!(
        focused(&rt),
        "tool-b",
        "ArrowRight moves across toolbar items and skips disabled buttons"
    );
    key(&mut rt, "ArrowLeft");
    assert_eq!(focused(&rt), "tool-a");
}

// ---- ContextualSaveBar ----

#[test]
fn save_bar_exposes_busy_state_while_saving() {
    let mut rt = runtime();
    let idle = node(&mut rt, "sb");
    assert_eq!(idle["role"], "status");
    assert!(!has(&idle, "busy"));

    rt.update(|s, _| s.saving = true);
    rt.advance(0.0);
    let busy = node(&mut rt, "sb");
    assert_eq!(busy["role"], "status");
    assert!(has(&busy, "busy"));
}

#[test]
fn save_bar_plain_escape_discards_when_not_saving() {
    let mut rt = runtime();
    assert!(rt.focus("sb:save"));

    // Modified Escape must not discard.
    assert!(!rt.key_down(&KeyEvent::new("Escape").shift()));
    assert!(!rt.key_down(&KeyEvent::new("Escape").ctrl()));
    assert!(!rt.key_down(&KeyEvent::new("Escape").alt()));
    assert!(!rt.key_down(&KeyEvent::new("Escape").cmd()));
    assert_eq!(rt.state().discards, 0);

    // Plain Escape from Save button triggers discard.
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().discards, 1);

    // Plain Escape from Discard button triggers discard.
    assert!(rt.focus("sb:discard"));
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().discards, 2);

    // While saving, Escape must not trigger discard.
    rt.update(|s, _| s.saving = true);
    rt.advance(0.0);
    assert!(rt.focus("sb:save"));
    assert!(!key(&mut rt, "Escape"));
    assert_eq!(rt.state().discards, 2);
}

// ---- Toast ----

#[test]
fn toast_exposes_accessible_label_and_description() {
    let mut rt = runtime();
    let a = rt.update(|s, _| {
        s.toasts.push(
            Toast::new(Tone::Danger, "Could not reach server.")
                .title("Sync failed")
                .sticky(),
        )
    });
    let b = rt.update(|s, _| {
        s.toasts
            .push(Toast::new(Tone::Success, "Saved draft.").sticky())
    });
    rt.advance(1.0);

    let alert = node(&mut rt, &format!("toasts:{a}"));
    assert_eq!(alert["role"], "alert");
    assert_eq!(alert["name"], "Sync failed");
    assert_eq!(alert["description"], "Could not reach server.");

    let status = node(&mut rt, &format!("toasts:{b}"));
    assert_eq!(status["role"], "status");
    assert_eq!(status["name"], "Saved draft.");
    assert!(status["description"].is_null());
}

#[test]
fn toast_plain_escape_dismisses_focused_toast() {
    let mut rt = runtime();
    let a = rt.update(|s, _| {
        s.toasts.push(
            Toast::new(Tone::Neutral, "Archived message.")
                .action("Undo")
                .sticky(),
        )
    });
    let b = rt.update(|s, _| {
        s.toasts.push(
            Toast::new(Tone::Warning, "Connection unstable.")
                .action("Retry")
                .sticky(),
        )
    });
    rt.advance(1.0);

    // Focus toast `a` action; modified Escape must not dismiss.
    assert!(rt.focus(&format!("toasts:{a}:action")));
    assert!(!rt.key_down(&KeyEvent::new("Escape").shift()));
    assert!(!rt.key_down(&KeyEvent::new("Escape").ctrl()));
    assert!(!rt.key_down(&KeyEvent::new("Escape").alt()));
    assert!(!rt.key_down(&KeyEvent::new("Escape").cmd()));
    assert_eq!(rt.state().toasts.shown_ids(), vec![a, b]);

    // Plain Escape dismisses only toast `a`.
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert_eq!(rt.state().toasts.shown_ids(), vec![b]);

    // Focus toast `b` close button; plain Escape dismisses toast `b`.
    assert!(rt.focus(&format!("toasts:{b}:close")));
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert!(rt.state().toasts.is_empty());
}

// ---- Pagination ----

#[test]
fn pagination_hides_decorative_ellipsis_from_a11y_tree() {
    let mut rt = runtime();
    let pager = node(&mut rt, "pager");
    assert_eq!(pager["role"], "navigation");

    let mut all = Vec::new();
    collect_nodes(&pager, &mut all);

    // No visible "…" ellipsis label should be exposed in the accessibility tree.
    let exposed_ellipsis: Vec<_> = all
        .iter()
        .filter(|n| n["name"] == "…" && !has(n, "hidden"))
        .collect();
    assert!(
        exposed_ellipsis.is_empty(),
        "decorative ellipsis should be hidden from assistive tech, found: {exposed_ellipsis:?}"
    );

    // Ellipsis slots should be marked hidden.
    let hidden_count = all.iter().filter(|n| has(n, "hidden")).count();
    assert_eq!(
        hidden_count, 2,
        "page 5 of 20 has two decorative ellipsis slots marked hidden"
    );

    // Interactive page buttons remain exposed.
    assert!(has(&node(&mut rt, "pager:p5"), "current"));
    assert_eq!(node(&mut rt, "pager:p1")["role"], "button");
    assert_eq!(node(&mut rt, "pager:p20")["role"], "button");
}
