//! A select narrower than its chosen words keeps them on one line, cut, inside its trigger.

#![forbid(unsafe_code)]

use serde_json::Value;
use weft::{Cx, El, Runtime, col};
use weft_kit::Select;

const LONG: &str = "Scanner user agent on an admin path, with more words after it";

fn view(_: &(), cx: &Cx) -> El<()> {
    col().pad(16.0).child(
        Select::new("sel", "Rule")
            .option(LONG)
            .selected(Some(0))
            .build(cx)
            .w(140.0),
    )
}

fn find<'a>(n: &'a Value, text: &str) -> Option<&'a Value> {
    if n["text"] == text {
        return Some(n);
    }
    n["children"].as_array()?.iter().find_map(|k| find(k, text))
}

#[test]
fn a_narrow_select_cuts_its_chosen_words_on_one_line() {
    let mut rt = Runtime::new((), view, (400.0, 200.0), 1.0, false);
    rt.frame();
    let trigger = rt.rect_of("sel").expect("the trigger is laid out");
    let tree = rt.tree();
    let words = find(&tree, LONG).expect("the chosen words are drawn");
    let (y, h) = (
        words["bounds"]["y"].as_f64().unwrap_or(0.0) as f32,
        words["bounds"]["h"].as_f64().unwrap_or(0.0) as f32,
    );
    assert!(
        y >= trigger.y - 0.5 && y + h <= trigger.y + trigger.h + 0.5,
        "the words ({y}, {h}) stay inside the trigger {trigger:?}"
    );
}
