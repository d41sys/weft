//! What a tool is told of a value that has a range (a slider, a progress bar), of a state between
//! on and off, of an answer that is not accepted, and what it can do about a value.

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use serde_json::Value;
use weft_core::{Adjust, Cx, El, Role, Runtime, col, el, text_field};

#[derive(Default)]
struct Ui {
    volume: f64,
    log: Vec<String>,
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .key("root")
        .w(320.0)
        .gap(8.0)
        .child(
            el().key("volume")
                .role(Role::Slider)
                .label("Volume")
                .focusable()
                .size(200.0, 20.0)
                .range(s.volume, 0.0, 100.0, 5.0)
                .value_text(format!("{:.0} percent", s.volume))
                .on_adjust_with(|s: &mut Ui, _, adjust| {
                    s.volume = match adjust {
                        Adjust::Increment => s.volume + 5.0,
                        Adjust::Decrement => s.volume - 5.0,
                        Adjust::Set(v) => v,
                    };
                    s.log.push(format!("{adjust:?}"));
                }),
        )
        .child(
            el().key("fixed")
                .role(Role::Slider)
                .label("Fixed")
                .focusable()
                .size(200.0, 20.0)
                .range(10.0, 0.0, 20.0, 1.0),
        )
        .child(
            el().key("some")
                .role(Role::Checkbox)
                .label("Some of them")
                .checked(false)
                .mixed()
                .focusable()
                .size(20.0, 20.0)
                .on_press(|_: &mut Ui| {}),
        )
        .child(
            el().key("load")
                .role(Role::ProgressBar)
                .label("Loading")
                .busy(true)
                .size(100.0, 6.0),
        )
        .child(
            text_field("email")
                .w(260.0)
                .pad(6.0)
                .label("Email")
                .invalid(true)
                .required(true)
                .describe("Must have an at sign"),
        )
}

fn attached() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            volume: 40.0,
            ..Ui::default()
        },
        view,
        (360.0, 400.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the whole tree");
    rt
}

fn find(n: &Value, key: &str) -> Option<Value> {
    if n["key"] == key {
        return Some(n.clone());
    }
    n["children"].as_array()?.iter().find_map(|c| find(c, key))
}

fn node(rt: &mut Runtime<Ui>, key: &str) -> Value {
    let tree = rt.a11y_json().expect("a tool is attached");
    find(&tree, key).unwrap_or_else(|| panic!("no node with the key {key}"))
}

fn names(n: &Value, field: &str) -> Vec<String> {
    n[field]
        .as_array()
        .map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

fn request(rt: &mut Runtime<Ui>, action: Action, key: &str, data: Option<ActionData>) -> bool {
    let target_node = NodeId(node(rt, key)["id"].as_u64().unwrap());
    rt.a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node,
        data,
    })
}

#[test]
fn a_slider_tells_its_value_range_and_the_steps_a_tool_may_take() {
    let mut rt = attached();
    let n = node(&mut rt, "volume");
    assert_eq!(n["role"], "slider");
    assert_eq!(n["value"], "40 percent");
    assert_eq!(
        (
            n["now"].as_f64(),
            n["min"].as_f64(),
            n["max"].as_f64(),
            n["step"].as_f64()
        ),
        (Some(40.0), Some(0.0), Some(100.0), Some(5.0))
    );
    let actions = names(&n, "actions");
    assert!(actions.contains(&"increment".to_string()), "{actions:?}");
    assert!(actions.contains(&"decrement".to_string()), "{actions:?}");
}

#[test]
fn increment_decrement_and_set_value_reach_the_handler() {
    let mut rt = attached();
    assert!(request(&mut rt, Action::Increment, "volume", None));
    assert_eq!(rt.state().volume, 45.0);
    assert!(request(&mut rt, Action::Decrement, "volume", None));
    assert!(request(&mut rt, Action::Decrement, "volume", None));
    assert_eq!(rt.state().volume, 35.0);
    assert!(request(
        &mut rt,
        Action::SetValue,
        "volume",
        Some(ActionData::NumericValue(72.0))
    ));
    assert_eq!(rt.state().volume, 72.0);
    // A tool that sends the number as text is understood too.
    assert!(request(
        &mut rt,
        Action::SetValue,
        "volume",
        Some(ActionData::Value("18".into()))
    ));
    assert_eq!(rt.state().volume, 18.0);
    // And the node follows what the handler did.
    let n = node(&mut rt, "volume");
    assert_eq!(n["now"].as_f64(), Some(18.0));
    assert_eq!(n["value"], "18 percent");
}

#[test]
fn a_value_with_no_handler_cannot_be_adjusted() {
    let mut rt = attached();
    let n = node(&mut rt, "fixed");
    assert_eq!(n["now"].as_f64(), Some(10.0));
    let actions = names(&n, "actions");
    assert!(!actions.contains(&"increment".to_string()), "{actions:?}");
    assert!(!request(&mut rt, Action::Increment, "fixed", None));
    assert!(!request(
        &mut rt,
        Action::SetValue,
        "fixed",
        Some(ActionData::NumericValue(3.0))
    ));
    assert!(rt.state().log.is_empty());
}

#[test]
fn a_box_that_is_neither_on_nor_off_is_mixed() {
    let mut rt = attached();
    let states = names(&node(&mut rt, "some"), "states");
    assert!(states.contains(&"mixed".to_string()), "{states:?}");
    assert!(!states.contains(&"checked".to_string()), "{states:?}");
}

#[test]
fn busy_and_invalid_and_required_are_told_with_the_help_line() {
    let mut rt = attached();
    let states = names(&node(&mut rt, "load"), "states");
    assert!(states.contains(&"busy".to_string()), "{states:?}");
    let email = node(&mut rt, "email");
    let states = names(&email, "states");
    assert!(states.contains(&"invalid".to_string()), "{states:?}");
    assert!(states.contains(&"required".to_string()), "{states:?}");
    assert_eq!(email["description"], "Must have an at sign");
}
