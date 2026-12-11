#![forbid(unsafe_code)]
//! Editable text fields carry `aria-expanded`, `aria-busy`, and expand/collapse actions into the
//! AccessKit tree alongside `has_popup`, `auto_complete`, `controls`, and `active_descendant`.

use accesskit::{
    Action, ActionRequest, AutoComplete, HasPopup, Node, NodeId, Role as AkRole, TreeId, TreeUpdate,
};
use serde_json::Value;
use weft_core::{Autocomplete, Cx, El, Popup, Role, Runtime, col, el, row, text, text_field};

#[derive(Default)]
struct Ui {
    open: bool,
    busy: bool,
    toggled_by_a11y: Vec<bool>,
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    let mut combo = text_field("combo")
        .w(240.0)
        .pad(4.0)
        .label("Command")
        .has_popup(Popup::ListBox)
        .autocomplete(Autocomplete::List)
        .expanded(s.open)
        .busy(s.busy)
        .controls("listbox");
    if s.open {
        combo = combo.active_descendant("opt-0");
    }

    let toggleable = text_field("toggleable")
        .w(240.0)
        .pad(4.0)
        .label("Toggleable combobox")
        .has_popup(Popup::ListBox)
        .expanded(s.open)
        .on_expand(|s: &mut Ui, open| {
            s.open = open;
            s.toggled_by_a11y.push(open);
        });

    let disabled_combo = text_field("disabled-combo")
        .w(240.0)
        .pad(4.0)
        .label("Disabled combobox")
        .disabled(true)
        .expanded(false)
        .on_expand(|s: &mut Ui, open| {
            s.toggled_by_a11y.push(open);
        });

    let plain = text_field("plain").w(240.0).pad(4.0).label("Plain");

    let mut root = col()
        .key("root")
        .w(320.0)
        .gap(8.0)
        .child(
            el().key("toggle-open")
                .size(1.0, 1.0)
                .on_press(|s: &mut Ui| s.open = !s.open),
        )
        .child(
            el().key("toggle-busy")
                .size(1.0, 1.0)
                .on_press(|s: &mut Ui| s.busy = !s.busy),
        )
        .child(combo)
        .child(toggleable)
        .child(disabled_combo)
        .child(plain);

    if s.open {
        root = root.child(
            col()
                .key("listbox")
                .role(Role::ListBox)
                .label("Suggestions")
                .child(
                    row()
                        .key("opt-0")
                        .role(Role::Option)
                        .selected(true)
                        .child(text("Open File")),
                ),
        );
    }

    root
}

fn attached(ui: Ui) -> Runtime<Ui> {
    let mut rt = Runtime::new(ui, view, (400.0, 600.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("initial accessibility tree");
    rt
}

fn find_json(n: &Value, key: &str) -> Option<Value> {
    if n["key"] == key {
        return Some(n.clone());
    }
    n["children"]
        .as_array()?
        .iter()
        .find_map(|c| find_json(c, key))
}

fn json_node(rt: &mut Runtime<Ui>, key: &str) -> Value {
    let tree = rt.a11y_json().expect("a11y active");
    find_json(&tree, key).unwrap_or_else(|| panic!("no node with key {key}"))
}

fn node_id(rt: &mut Runtime<Ui>, key: &str) -> NodeId {
    NodeId(json_node(rt, key)["id"].as_u64().expect("node id"))
}

fn ak_node(update: &TreeUpdate, id: NodeId) -> &Node {
    update
        .nodes
        .iter()
        .find(|(nid, _)| *nid == id)
        .map(|(_, node)| node)
        .unwrap_or_else(|| panic!("node {id:?} missing from TreeUpdate"))
}

fn states(n: &Value) -> Vec<String> {
    n["states"]
        .as_array()
        .map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

#[test]
fn text_field_emits_expanded_false_and_true_in_accesskit_tree() {
    let mut rt = attached(Ui::default());
    let combo_id = node_id(&mut rt, "combo");
    let plain_id = node_id(&mut rt, "plain");

    // Closed state: expanded(false) reaches AccessKit alongside has_popup and auto_complete.
    let closed_tree = rt.a11y_tree_update();
    let combo = ak_node(&closed_tree, combo_id);
    assert_eq!(combo.role(), AkRole::TextInput);
    assert_eq!(combo.is_expanded(), Some(false));
    assert_eq!(combo.has_popup(), Some(HasPopup::Listbox));
    assert_eq!(combo.auto_complete(), Some(AutoComplete::List));
    assert!(!combo.supports_action(Action::Expand));
    assert!(!combo.supports_action(Action::Collapse));
    assert!(states(&json_node(&mut rt, "combo")).contains(&"collapsed".to_string()));

    // A plain text_field without .expanded(...) keeps is_expanded() == None.
    let plain = ak_node(&closed_tree, plain_id);
    assert_eq!(plain.is_expanded(), None);

    // Open the popup and verify incremental update + full tree both emit expanded(true),
    // controls, and active_descendant.
    assert!(rt.press_key("toggle-open"));
    let diff = rt
        .a11y_update()
        .expect("opening combobox must produce an incremental a11y update");
    let diff_combo = ak_node(&diff, combo_id);
    assert_eq!(diff_combo.is_expanded(), Some(true));

    let open_tree = rt.a11y_tree_update();
    let listbox_id = node_id(&mut rt, "listbox");
    let opt0_id = node_id(&mut rt, "opt-0");
    let combo_open = ak_node(&open_tree, combo_id);
    assert_eq!(combo_open.role(), AkRole::TextInput);
    assert_eq!(combo_open.is_expanded(), Some(true));
    assert_eq!(combo_open.has_popup(), Some(HasPopup::Listbox));
    assert_eq!(combo_open.controls(), &[listbox_id]);
    assert_eq!(combo_open.active_descendant(), Some(opt0_id));
    assert!(states(&json_node(&mut rt, "combo")).contains(&"expanded".to_string()));

    // Close again and verify incremental update flips back to expanded(false).
    assert!(rt.press_key("toggle-open"));
    let diff_close = rt
        .a11y_update()
        .expect("closing combobox must produce an incremental a11y update");
    assert_eq!(ak_node(&diff_close, combo_id).is_expanded(), Some(false));
}

#[test]
fn text_field_emits_busy_state_in_accesskit_tree() {
    let mut rt = attached(Ui::default());
    let combo_id = node_id(&mut rt, "combo");

    let initial = rt.a11y_tree_update();
    assert!(!ak_node(&initial, combo_id).is_busy());

    assert!(rt.press_key("toggle-busy"));
    let diff = rt
        .a11y_update()
        .expect("setting busy on text_field must produce an incremental update");
    assert!(ak_node(&diff, combo_id).is_busy());
    assert!(states(&json_node(&mut rt, "combo")).contains(&"busy".to_string()));
}

#[test]
fn text_field_with_on_expand_advertises_and_handles_expand_collapse_actions() {
    let mut rt = attached(Ui::default());
    let toggle_id = node_id(&mut rt, "toggleable");
    let disabled_id = node_id(&mut rt, "disabled-combo");

    let closed_tree = rt.a11y_tree_update();
    let toggle_closed = ak_node(&closed_tree, toggle_id);
    assert_eq!(toggle_closed.is_expanded(), Some(false));
    assert!(toggle_closed.supports_action(Action::Expand));
    assert!(!toggle_closed.supports_action(Action::Collapse));

    // Disabled field reports expanded state but does not advertise Expand/Collapse actions.
    let disabled_node = ak_node(&closed_tree, disabled_id);
    assert_eq!(disabled_node.is_expanded(), Some(false));
    assert!(!disabled_node.supports_action(Action::Expand));
    assert!(!disabled_node.supports_action(Action::Collapse));

    // Assistive tech sends Action::Expand.
    assert!(rt.a11y_action(ActionRequest {
        action: Action::Expand,
        target_tree: TreeId::ROOT,
        target_node: toggle_id,
        data: None,
    }));
    let open_tree = rt.a11y_tree_update();
    let toggle_open = ak_node(&open_tree, toggle_id);
    assert_eq!(toggle_open.is_expanded(), Some(true));
    assert!(toggle_open.supports_action(Action::Collapse));
    assert!(!toggle_open.supports_action(Action::Expand));

    // Assistive tech sends Action::Collapse.
    assert!(rt.a11y_action(ActionRequest {
        action: Action::Collapse,
        target_tree: TreeId::ROOT,
        target_node: toggle_id,
        data: None,
    }));
    let closed_again = rt.a11y_tree_update();
    assert_eq!(ak_node(&closed_again, toggle_id).is_expanded(), Some(false));
    assert_eq!(rt.state().toggled_by_a11y, vec![true, false]);
}
