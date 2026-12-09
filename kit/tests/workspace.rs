//! `Workspace`: toggling and resizing the side panels, and working the tabs.

#![forbid(unsafe_code)]

mod common;

use common::{key, rect};
use weft::{Cx, El, Runtime, col, text};
use weft_kit::{
    StatusBar, StatusBarItem, WindowTitlebar, Workspace, WorkspaceHost, WorkspaceLabels,
    WorkspaceModel, WorkspaceTab,
};

struct Ui {
    ws: WorkspaceModel,
    closed: usize,
}

impl WorkspaceHost for Ui {
    fn workspace(&mut self) -> &mut WorkspaceModel {
        &mut self.ws
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let labels = WorkspaceLabels::new("Sidebar", "Inspector", "Files", |n| format!("Close {n}"))
        .dividers("Resize sidebar", "Resize inspector");
    col().key("root").w_full().h_full().child(
        Workspace::<Ui>::new("w", labels, &s.ws)
            .titlebar(WindowTitlebar::new("w:title", "Notes"))
            .sidebar(col().key("side").child(text("Tree")))
            .content(col().key("body").child(text("Body")))
            .inspector(col().key("insp").child(text("Props")))
            .status_bar(StatusBar::new().leading(StatusBarItem::new("Ready")))
            .on_close_tab(|s, _| s.closed += 1)
            .build(cx),
    )
}

fn app() -> Runtime<Ui> {
    let mut ws = WorkspaceModel::new();
    ws.open_tab(WorkspaceTab::new("a", "Alpha"));
    ws.open_tab(WorkspaceTab::new("b", "Beta"));
    Runtime::new(Ui { ws, closed: 0 }, view, (1200.0, 700.0), 1.0, false)
}

#[test]
fn the_toggles_hide_and_show_the_side_panels() {
    let mut rt = app();
    assert!(rt.rect_of("side").is_some() && rt.rect_of("insp").is_some());
    assert!(rt.press_key("w:toggle-sidebar"));
    assert!(rt.press_key("w:toggle-inspector"));
    let _ = rt.frame();
    // The panes ease shut, their content fading out, then they are gone.
    rt.advance(1.0);
    let _ = rt.frame();
    assert!(rt.rect_of("side").is_none() && rt.rect_of("insp").is_none());
    let body = rect(&mut rt, "body");
    assert!(
        body.w > 1100.0,
        "the content takes the whole width: {body:?}"
    );
}

#[test]
fn the_inspector_is_sized_from_its_side() {
    let mut rt = app();
    let before = rect(&mut rt, "w:inspector:divider");
    // Dragging the inspector's divider left makes the inspector wider.
    rt.pointer_down(before.x + 1.0, before.y + 100.0);
    rt.pointer_move(before.x - 20.0, before.y + 100.0);
    rt.pointer_move(before.x - 39.0, before.y + 100.0);
    rt.pointer_up(before.x - 39.0, before.y + 100.0);
    assert_eq!(rt.state().ws.inspector.size(), 320.0);
    // And ArrowRight on it narrows it, as the divider goes right.
    assert!(rt.focus("w:inspector:divider"));
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().ws.inspector.size(), 304.0);
    // A resize from the keyboard eases to the new width.
    rt.advance(1.0);
    let _ = rt.frame();
    let insp = rect(&mut rt, "insp");
    assert!(
        (insp.x + insp.w - 1200.0).abs() < 1.0,
        "it stays at the end: {insp:?}"
    );
}

#[test]
fn tabs_open_and_close_in_the_model() {
    let mut rt = app();
    assert_eq!(rt.state().ws.active.as_deref(), Some("b"));
    assert!(rt.press_key("w:tabs:a"));
    assert_eq!(rt.state().ws.active.as_deref(), Some("a"));
    assert!(rt.press_key("w:tabs:a:close"));
    assert_eq!(rt.state().ws.tabs.len(), 1);
    assert_eq!(rt.state().ws.active.as_deref(), Some("b"));
    assert_eq!(rt.state().closed, 1);
}

struct Two {
    left: WorkspaceModel,
    right: WorkspaceModel,
}

struct Left;
struct Right;

impl WorkspaceHost<Left> for Two {
    fn workspace(&mut self) -> &mut WorkspaceModel {
        &mut self.left
    }
}

impl WorkspaceHost<Right> for Two {
    fn workspace(&mut self) -> &mut WorkspaceModel {
        &mut self.right
    }
}

#[test]
fn one_state_hosts_two_workspaces_that_change_apart() {
    fn view(s: &Two, cx: &Cx) -> El<Two> {
        let labels = || WorkspaceLabels::new("Sidebar", "Inspector", "Files", |n| n.to_string());
        weft::row()
            .w_full()
            .h_full()
            .child(
                Workspace::<Two, Left>::hosted("l", labels(), &s.left)
                    .titlebar(WindowTitlebar::new("l:title", "Left"))
                    .sidebar(col().key("l-side"))
                    .build(cx)
                    .w(600.0),
            )
            .child(
                Workspace::<Two, Right>::hosted("r", labels(), &s.right)
                    .titlebar(WindowTitlebar::new("r:title", "Right"))
                    .sidebar(col().key("r-side"))
                    .build(cx)
                    .w(600.0),
            )
    }
    let two = Two {
        left: WorkspaceModel::new(),
        right: WorkspaceModel::new(),
    };
    let mut rt = Runtime::new(two, view, (1200.0, 700.0), 1.0, false);
    assert!(rt.press_key("r:toggle-sidebar"));
    let _ = rt.frame();
    // The pane eases shut, its content fading out, then it is gone.
    rt.advance(1.0);
    let _ = rt.frame();
    assert!(rt.rect_of("l-side").is_some(), "the left keeps its sidebar");
    assert!(rt.rect_of("r-side").is_none(), "the right hid its own");
    assert!(rt.state().left.sidebar_open && !rt.state().right.sidebar_open);
}
