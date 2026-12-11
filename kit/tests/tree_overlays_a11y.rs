//! WAI-ARIA APG semantics and keyboard navigation tests for `JsonViewer`, `Collapsible`,
//! `Accordion`, `Sheet`, and `Popconfirm` (Issue #241).

#![forbid(unsafe_code)]

mod common;

use std::collections::BTreeSet;

use common::{focused, has, key, list, node};
use weft::{Cx, El, Runtime, col, text};
use weft_kit::{
    Accordion, AccordionItem, Button, Collapsible, Edge, JsonValue, JsonViewer, Popconfirm, Sheet,
};

// ---- JsonViewer ----

struct JsonUi {
    root: JsonValue,
    expanded: BTreeSet<String>,
    copied: Vec<String>,
}

impl JsonUi {
    fn new() -> Self {
        let root = JsonValue::object([
            ("name", JsonValue::str("weft")),
            (
                "meta",
                JsonValue::object([
                    ("version", JsonValue::Number(2.0)),
                    ("ok", JsonValue::Bool(true)),
                ]),
            ),
            (
                "items",
                JsonValue::array([JsonValue::str("alpha"), JsonValue::str("beta")]),
            ),
            ("empty", JsonValue::object(Vec::<(&str, JsonValue)>::new())),
            ("nil", JsonValue::Null),
        ]);
        let mut expanded = BTreeSet::new();
        expanded.insert("$".into());
        expanded.insert("$.meta".into());
        Self {
            root,
            expanded,
            copied: Vec::new(),
        }
    }
}

fn json_view(s: &JsonUi, cx: &Cx) -> El<JsonUi> {
    col().w_full().pad(8.0).child(
        JsonViewer::new("jv", s.root.clone(), &s.expanded)
            .on_toggle(|st: &mut JsonUi, _, path| {
                if !st.expanded.remove(&path) {
                    st.expanded.insert(path);
                }
            })
            .on_copy_path(|st: &mut JsonUi, _, path| {
                st.copied.push(path);
            })
            .build(cx),
    )
}

fn json_runtime() -> Runtime<JsonUi> {
    let mut rt = Runtime::new(JsonUi::new(), json_view, (480.0, 400.0), 1.0, false);
    rt.frame();
    rt
}

fn press<S: 'static>(rt: &mut Runtime<S>, name: &str) -> bool {
    let handled = key(rt, name);
    rt.frame();
    handled
}

#[test]
fn json_viewer_exposes_tree_item_expanded_and_level_semantics() {
    let mut rt = json_runtime();

    let tree = node(&mut rt, "jv");
    assert_eq!(tree["role"], "tree");

    let root = node(&mut rt, "jv:$");
    assert_eq!(root["role"], "tree-item");
    assert_eq!(root["level"], 1);
    assert!(has(&root, "expanded"));

    let name = node(&mut rt, "jv:$.name");
    assert_eq!(name["role"], "tree-item");
    assert_eq!(name["level"], 2);
    assert!(!has(&name, "expanded"));
    assert!(!has(&name, "collapsed"));

    let meta = node(&mut rt, "jv:$.meta");
    assert_eq!(meta["level"], 2);
    assert!(has(&meta, "expanded"));

    let version = node(&mut rt, "jv:$.meta.version");
    assert_eq!(version["level"], 3);
    assert!(!has(&version, "expanded"));
    assert!(!has(&version, "collapsed"));

    let items = node(&mut rt, "jv:$.items");
    assert_eq!(items["level"], 2);
    assert!(has(&items, "collapsed"));
}

#[test]
fn json_viewer_supports_apg_tree_keyboard_navigation() {
    let mut rt = json_runtime();

    assert!(rt.focus("jv:$"));
    rt.frame();
    assert_eq!(focused(&rt), "jv:$");

    // ArrowDown traverses visible rows in preorder.
    assert!(press(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "jv:$.name");
    assert!(press(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "jv:$.meta");
    assert!(press(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "jv:$.meta.version");

    // ArrowUp moves back up.
    assert!(press(&mut rt, "ArrowUp"));
    assert_eq!(focused(&rt), "jv:$.meta");

    // End / Home jump to last / first visible item.
    assert!(press(&mut rt, "End"));
    assert_eq!(focused(&rt), "jv:$.nil");
    // ArrowDown at last item stays clamped.
    assert!(press(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "jv:$.nil");

    assert!(press(&mut rt, "Home"));
    assert_eq!(focused(&rt), "jv:$");
    // ArrowUp at first item stays clamped.
    assert!(press(&mut rt, "ArrowUp"));
    assert_eq!(focused(&rt), "jv:$");

    // ArrowRight on collapsed container expands it without moving focus.
    assert!(rt.focus("jv:$.items"));
    rt.frame();
    assert!(!rt.state().expanded.contains("$.items"));
    assert!(press(&mut rt, "ArrowRight"));
    assert!(rt.state().expanded.contains("$.items"));
    assert_eq!(focused(&rt), "jv:$.items");
    assert!(has(&node(&mut rt, "jv:$.items"), "expanded"));

    // ArrowRight on expanded container moves focus to first child.
    assert!(press(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "jv:$.items[0]");
    assert_eq!(node(&mut rt, "jv:$.items[0]")["level"], 3);

    // ArrowRight on a leaf is a no-op.
    assert!(!press(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "jv:$.items[0]");

    // ArrowLeft on leaf moves focus to parent container.
    assert!(press(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "jv:$.items");

    // ArrowLeft on expanded container collapses it without moving focus.
    assert!(press(&mut rt, "ArrowLeft"));
    assert!(!rt.state().expanded.contains("$.items"));
    assert_eq!(focused(&rt), "jv:$.items");
    assert!(has(&node(&mut rt, "jv:$.items"), "collapsed"));

    // ArrowLeft on collapsed container moves focus to its parent.
    assert!(press(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "jv:$");

    // Collapsing root then pressing ArrowLeft again does nothing (no parent).
    assert!(press(&mut rt, "ArrowLeft"));
    assert!(!rt.state().expanded.contains("$"));
    assert_eq!(focused(&rt), "jv:$");
    assert!(!press(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "jv:$");
}

#[test]
fn json_viewer_enter_and_space_still_toggle_and_copy() {
    let mut rt = json_runtime();

    // Enter toggles collapsed container open; Space toggles it closed again.
    assert!(rt.focus("jv:$.items"));
    rt.frame();
    assert!(press(&mut rt, "Enter"));
    assert!(rt.state().expanded.contains("$.items"));
    assert!(press(&mut rt, " "));
    assert!(!rt.state().expanded.contains("$.items"));

    // Enter on a leaf triggers copy_path.
    assert!(rt.focus("jv:$.name"));
    rt.frame();
    assert!(press(&mut rt, "Enter"));
    assert_eq!(rt.state().copied, vec!["$.name"]);

    // ArrowRight on an expanded empty container returns false.
    assert!(rt.focus("jv:$.empty"));
    rt.frame();
    assert!(press(&mut rt, "ArrowRight"));
    assert!(rt.state().expanded.contains("$.empty"));
    assert!(!press(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "jv:$.empty");
}

// ---- Collapsible & Accordion ----

struct DisclosureUi {
    col_open: bool,
    acc_open: Vec<String>,
    body_clicks: usize,
}

fn disclosure_view(s: &DisclosureUi, cx: &Cx) -> El<DisclosureUi> {
    col()
        .w_full()
        .pad(8.0)
        .gap(8.0)
        .child(
            Collapsible::new("c1", "Release notes", s.col_open)
                .body(text("Body content"))
                .on_toggle(|st: &mut DisclosureUi, _, on| st.col_open = on)
                .build(cx),
        )
        .child(
            Accordion::new("acc", s.acc_open.iter().cloned())
                .item(AccordionItem::new(
                    "one",
                    "First",
                    Button::new("acc-inner-btn", "Inside action")
                        .on_press(|st: &mut DisclosureUi, _| st.body_clicks += 1)
                        .build(cx),
                ))
                .item(AccordionItem::new("two", "Second", text("Two")))
                .item(AccordionItem::new("three", "Third", text("Three")))
                .on_toggle(|st: &mut DisclosureUi, _, id| {
                    if let Some(pos) = st.acc_open.iter().position(|x| x == &id) {
                        st.acc_open.remove(pos);
                    } else {
                        st.acc_open.push(id);
                    }
                })
                .build(cx),
        )
}

#[test]
fn collapsible_header_controls_body_when_open_and_omits_when_closed() {
    let mut rt = Runtime::new(
        DisclosureUi {
            col_open: false,
            acc_open: vec!["one".into()],
            body_clicks: 0,
        },
        disclosure_view,
        (480.0, 480.0),
        1.0,
        false,
    );
    rt.frame();

    let closed = node(&mut rt, "c1:header");
    assert!(has(&closed, "collapsed"));
    assert!(
        list(&closed, "controls").is_empty(),
        "closed collapsible must not advertise dangling controls"
    );

    // Open via keyboard Enter.
    assert!(rt.focus("c1:header"));
    rt.frame();
    assert!(press(&mut rt, "Enter"));
    assert!(rt.state().col_open);

    let open = node(&mut rt, "c1:header");
    assert!(has(&open, "expanded"));
    assert_eq!(list(&open, "controls"), vec!["c1:body"]);
    let _body = node(&mut rt, "c1:body");

    // Space closes it again and removes the controls relation.
    assert!(press(&mut rt, " "));
    assert!(!rt.state().col_open);
    let closed_again = node(&mut rt, "c1:header");
    assert!(has(&closed_again, "collapsed"));
    assert!(list(&closed_again, "controls").is_empty());

    // Accordion open item also wires controls to its body.
    let acc_open = node(&mut rt, "acc:one:header");
    assert!(has(&acc_open, "expanded"));
    assert_eq!(list(&acc_open, "controls"), vec!["acc:one:body"]);
    let acc_closed = node(&mut rt, "acc:two:header");
    assert!(has(&acc_closed, "collapsed"));
    assert!(list(&acc_closed, "controls").is_empty());
}

#[test]
fn accordion_supports_arrow_home_end_on_headers_without_stealing_body_keys() {
    let mut rt = Runtime::new(
        DisclosureUi {
            col_open: false,
            acc_open: vec!["one".into()],
            body_clicks: 0,
        },
        disclosure_view,
        (480.0, 480.0),
        1.0,
        false,
    );
    rt.frame();

    assert!(rt.focus("acc:one:header"));
    rt.frame();

    assert!(press(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "acc:two:header");

    assert!(press(&mut rt, "End"));
    assert_eq!(focused(&rt), "acc:three:header");

    // ArrowDown wraps cleanly to first header.
    assert!(press(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "acc:one:header");

    // ArrowUp wraps to last header.
    assert!(press(&mut rt, "ArrowUp"));
    assert_eq!(focused(&rt), "acc:three:header");

    assert!(press(&mut rt, "Home"));
    assert_eq!(focused(&rt), "acc:one:header");

    // Focusing an interactive element inside an open body must not jump headers on ArrowDown/End.
    assert!(rt.focus("acc-inner-btn"));
    rt.frame();
    press(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "acc-inner-btn");
    press(&mut rt, "End");
    assert_eq!(focused(&rt), "acc-inner-btn");
}

// ---- Drawer & Popconfirm ----

struct OverlayUi {
    drawer_open: bool,
    pop_open: bool,
    confirmed: usize,
    cancelled: usize,
    dismissed: usize,
}

fn overlay_view(s: &OverlayUi, cx: &Cx) -> El<OverlayUi> {
    let mut root = col()
        .w_full()
        .h_full()
        .pad(16.0)
        .gap(12.0)
        .child(
            Button::new("open-drawer", "Open drawer")
                .on_press(|st: &mut OverlayUi, _| st.drawer_open = true)
                .build(cx),
        )
        .child(
            Button::new("delete-anchor", "Delete token")
                .on_press(|st: &mut OverlayUi, _| st.pop_open = true)
                .build(cx),
        );

    if s.drawer_open {
        let [dim, panel] = Sheet::new("dr", "Workspace drawer", Edge::Bottom)
            .description("Quick workspace settings and filters.")
            .initial_focus("dr-secondary")
            .child(Button::new("dr-primary", "Primary").build(cx))
            .child(Button::new("dr-secondary", "Secondary").build(cx))
            .on_dismiss(|st: &mut OverlayUi, _| {
                st.drawer_open = false;
                st.dismissed += 1;
            })
            .build(cx);
        root = root.child(dim).child(panel);
    }

    if s.pop_open {
        root = root.child(
            Popconfirm::new("pc", "delete-anchor", "Delete token?")
                .description("This action cannot be undone.")
                .on_confirm(|st: &mut OverlayUi, _| {
                    st.confirmed += 1;
                    st.pop_open = false;
                })
                .on_cancel(|st: &mut OverlayUi, _| {
                    st.cancelled += 1;
                    st.pop_open = false;
                })
                .build(cx),
        );
    }

    root
}

#[test]
fn sheet_wires_description_and_initial_focus() {
    let mut rt = Runtime::new(
        OverlayUi {
            drawer_open: false,
            pop_open: false,
            confirmed: 0,
            cancelled: 0,
            dismissed: 0,
        },
        overlay_view,
        (600.0, 500.0),
        1.0,
        false,
    );
    rt.frame();

    assert!(rt.press_key("open-drawer"));
    rt.frame();
    assert!(rt.state().drawer_open);

    let dr = node(&mut rt, "dr");
    assert_eq!(dr["role"], "dialog");
    assert_eq!(dr["name"], "Workspace drawer");
    assert_eq!(dr["description"], "Quick workspace settings and filters.");
    assert!(has(&dr, "modal"));
    assert_eq!(
        focused(&rt),
        "dr-secondary",
        "Sheet::initial_focus must move focus to the requested control"
    );

    assert!(press(&mut rt, "Escape"));
    assert!(!rt.state().drawer_open);
    assert_eq!(rt.state().dismissed, 1);
}

#[test]
fn popconfirm_wires_description_and_focuses_cancel_by_default() {
    let mut rt = Runtime::new(
        OverlayUi {
            drawer_open: false,
            pop_open: false,
            confirmed: 0,
            cancelled: 0,
            dismissed: 0,
        },
        overlay_view,
        (600.0, 500.0),
        1.0,
        false,
    );
    rt.frame();

    assert!(rt.press_key("delete-anchor"));
    rt.frame();
    assert!(rt.state().pop_open);

    let pc = node(&mut rt, "pc");
    assert_eq!(pc["role"], "dialog");
    assert_eq!(pc["name"], "Delete token?");
    assert_eq!(pc["description"], "This action cannot be undone.");
    assert_eq!(
        focused(&rt),
        "pc:cancel",
        "Popconfirm must focus Cancel safely on open"
    );

    // Pressing Enter immediately activates the safe Cancel button, not Confirm.
    assert!(press(&mut rt, "Enter"));
    assert!(!rt.state().pop_open);
    assert_eq!(rt.state().cancelled, 1);
    assert_eq!(rt.state().confirmed, 0);

    // Reopen and confirm via the confirm button, then reopen and dismiss via Escape.
    assert!(rt.press_key("delete-anchor"));
    rt.frame();
    assert!(rt.press_key("pc:confirm"));
    rt.frame();
    assert!(!rt.state().pop_open);
    assert_eq!(rt.state().confirmed, 1);

    assert!(rt.press_key("delete-anchor"));
    rt.frame();
    assert!(press(&mut rt, "Escape"));
    assert!(!rt.state().pop_open);
    assert_eq!(rt.state().cancelled, 2);
}
