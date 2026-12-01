//! What the tests of the parts share: keys, the tool's node of an element, and boxes.

#![allow(dead_code)]

use serde_json::Value;
use weft::{Key, KeyEvent, Rect, Runtime};

/// A key goes down with no chord.
pub fn key<S: 'static>(rt: &mut Runtime<S>, name: &str) -> bool {
    rt.key_down(&KeyEvent::new(name))
}

/// A key goes down with Alt.
pub fn alt<S: 'static>(rt: &mut Runtime<S>, name: &str) -> bool {
    rt.key_down(&KeyEvent::new(name).alt())
}

/// What the person has the focus on, as text.
pub fn focused<S: 'static>(rt: &Runtime<S>) -> String {
    rt.focused()
        .map_or(String::new(), |k: Key| k.as_str().to_string())
}

/// The box of the element with this key.
pub fn rect<S: 'static>(rt: &mut Runtime<S>, key: &str) -> Rect {
    rt.rect_of(key)
        .unwrap_or_else(|| panic!("no element has the key {key}"))
}

/// The node a tool has for the element with this key (a tool must be attached).
pub fn node<S: 'static>(rt: &mut Runtime<S>, key: &str) -> Value {
    fn find(n: &Value, key: &str) -> Option<Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().expect("a tool is attached");
    find(&tree, key).unwrap_or_else(|| panic!("no node with the key {key}"))
}

/// The states, actions or another list of a node.
pub fn list(n: &Value, field: &str) -> Vec<String> {
    n[field]
        .as_array()
        .map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

/// Whether the node has this state.
pub fn has(n: &Value, state: &str) -> bool {
    list(n, "states").iter().any(|s| s == state)
}
