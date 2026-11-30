//! Keys through the real window: the gallery opens a window, plays keys and clicks into it as
//! system events (`WEFT_SELF_DRIVE`, see `weft-platform`), and writes its tree
//! (`WEFT_SELF_DRIVE_OUT`) for this test to read. What no other test covers is the path of a key
//! through the window's view: its `keyDown:`, the input method (`insertText:`,
//! `doCommandBySelector:`) and then the scene.
//!
//! It needs a display and a window server, so it is ignored by `cargo test`:
//! `scripts/key-smoke.sh` builds and runs it. The pasteboard is not touched.
//!
//! Each case starts the gallery again, goes to the Text fields page and plays its steps, so
//! a failure names the keys that went wrong.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// A folder for the files of a run that is gone when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        let dir = std::env::temp_dir().join(format!("weft-key-smoke-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder for the run");
        Scratch(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn gallery() -> Command {
    Command::new(env!("CARGO_BIN_EXE_weft-gallery"))
}

/// The element with this key, anywhere in the tree.
fn find<'a>(tree: &'a Value, key: &str) -> Option<&'a Value> {
    if tree["key"] == key {
        return Some(tree);
    }
    tree["children"]
        .as_array()?
        .iter()
        .find_map(|child| find(child, key))
}

/// The element whose focus the tree shows.
fn focused_key(tree: &Value) -> Option<String> {
    if tree["focused"] == true {
        return tree["key"].as_str().map(str::to_string);
    }
    tree["children"].as_array()?.iter().find_map(focused_key)
}

/// Where the middle of an element is, in logical px from the window's top left.
fn middle(tree: &Value, key: &str) -> (f64, f64) {
    let b = &find(tree, key).unwrap_or_else(|| panic!("no element `{key}` in the tree"))["bounds"];
    let n = |k: &str| b[k].as_f64().expect("a number");
    (n("x") + n("w") / 2.0, n("y") + n("h") / 2.0)
}

/// The tree of the Text fields page as the gallery lays it out headless, for the places to click.
fn page_tree(dir: &Scratch) -> Value {
    let script = dir.path("page.weft");
    std::fs::write(&script, "press nav-fields\nsettle\n").expect("a script");
    let out = gallery()
        .arg("--script")
        .arg(&script)
        .arg("--tree")
        .output()
        .expect("the gallery starts");
    assert!(
        out.status.success(),
        "the headless run failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("a tree")
}

/// Plays `steps` into a window of the gallery and returns the tree it wrote when they were
/// done.
fn play(dir: &Scratch, case: &str, steps: &str) -> Value {
    let file = dir.path(&format!("{case}.steps"));
    let out = dir.path(&format!("{case}.json"));
    std::fs::write(&file, steps).expect("the steps");
    let run = gallery()
        .env("WEFT_SELF_DRIVE", &file)
        .env("WEFT_SELF_DRIVE_OUT", &out)
        .output()
        .expect("the gallery starts");
    assert!(
        run.status.success(),
        "{case}: the run ended with {}:\n{}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    let text = std::fs::read_to_string(&out).expect("the tree was written");
    serde_json::from_str(&text).expect("a tree")
}

fn value<'a>(tree: &'a Value, key: &str) -> &'a str {
    find(tree, key).unwrap_or_else(|| panic!("no element `{key}`"))["value"]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` has no value"))
}

fn text<'a>(tree: &'a Value, key: &str) -> &'a str {
    find(tree, key).unwrap_or_else(|| panic!("no element `{key}`"))["text"]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` has no text"))
}

fn click(tree: &Value, key: &str) -> String {
    let (x, y) = middle(tree, key);
    format!("click {x} {y}\n")
}

#[test]
#[ignore = "needs a display: scripts/key-smoke.sh"]
fn keys_reach_the_fields() {
    let dir = Scratch::new();
    let page = page_tree(&dir);
    // The page, then the one-line field, as a person would.
    let to_name = format!("{}{}", click(&page, "nav-fields"), click(&page, "name"));

    // One-line field: letters, space, Backspace, the arrows, Cmd+A, Enter.
    let mut steps = format!("{to_name}type ab c\n");
    let tree = play(&dir, "letters", &steps);
    assert_eq!(value(&tree, "name"), "ab c", "letters and a space");
    assert_eq!(find(&tree, "name").unwrap()["caret"], 4);
    assert_eq!(
        focused_key(&tree).as_deref(),
        Some("name"),
        "the click focused it"
    );

    steps.push_str("key Backspace\n");
    let tree = play(&dir, "backspace", &steps);
    assert_eq!(value(&tree, "name"), "ab ", "Backspace");

    steps.push_str("key ArrowLeft\ntype X\n");
    let tree = play(&dir, "arrow", &steps);
    assert_eq!(
        value(&tree, "name"),
        "abX ",
        "Left, then a letter before the space"
    );
    assert_eq!(find(&tree, "name").unwrap()["caret"], 3);

    let tree = play(
        &dir,
        "home-end-delete",
        &format!(
            "{to_name}type abc\nkey Home\nkey Delete\nkey End\ntype d\nkey ArrowLeft\nkey ArrowRight\nkey ArrowLeft shift\n"
        ),
    );
    assert_eq!(value(&tree, "name"), "bcd", "Home, forward Delete, End");
    assert_eq!(
        find(&tree, "name").unwrap()["selection"],
        serde_json::json!([2, 3]),
        "Shift+Left"
    );

    steps.push_str("key a cmd\ntype z\n");
    let tree = play(&dir, "select-all", &steps);
    assert_eq!(
        value(&tree, "name"),
        "z",
        "Cmd+A, then a letter replaces everything"
    );

    steps.push_str("key Enter\n");
    let tree = play(&dir, "enter", &steps);
    assert_eq!(
        text(&tree, "greeting"),
        "Hello, z.",
        "Enter submits a one-line field"
    );
    assert_eq!(value(&tree, "name"), "z");

    steps.push_str("key Escape\n");
    let tree = play(&dir, "escape", &steps);
    assert_eq!(
        value(&tree, "name"),
        "z",
        "Escape puts nothing in the field"
    );
    assert_eq!(focused_key(&tree).as_deref(), Some("name"));

    // Tab goes on to the next field that takes text (the read-only one is first, then the
    // limited one), and Shift+Tab comes back.
    steps.push_str("key Tab\n");
    let tree = play(&dir, "tab", &steps);
    assert_eq!(focused_key(&tree).as_deref(), Some("read-only"), "Tab");
    steps.push_str("key Tab\ntype x y\n");
    let tree = play(&dir, "tab-type", &steps);
    assert_eq!(focused_key(&tree).as_deref(), Some("short"), "Tab again");
    assert_eq!(value(&tree, "short"), "x y");
    assert_eq!(value(&tree, "read-only"), "tiếng Việt, 日本語 and 👍🏽");
    steps.push_str("key Tab shift\n");
    let tree = play(&dir, "backtab", &steps);
    assert_eq!(
        focused_key(&tree).as_deref(),
        Some("read-only"),
        "Shift+Tab"
    );

    // The limit counts what is typed: twelve graphemes.
    let tree = play(
        &dir,
        "limit",
        &format!(
            "{}{}type hello world again\n",
            click(&page, "nav-fields"),
            click(&page, "short")
        ),
    );
    assert_eq!(value(&tree, "short"), "hello world ", "max_len(12)");

    // A field that is not in focus takes nothing: with no click the keys go to the page.
    let tree = play(
        &dir,
        "no-focus",
        &format!("{}type abc\n", click(&page, "nav-fields")),
    );
    assert_eq!(value(&tree, "name"), "", "nothing has the focus");
}

#[test]
#[ignore = "needs a display: scripts/key-smoke.sh"]
fn lines_reach_the_areas() {
    let dir = Scratch::new();
    let page = page_tree(&dir);
    let nav = click(&page, "nav-fields");

    // A text area: Cmd+Down is the end, Enter and Shift+Enter each start a line.
    let tree = play(
        &dir,
        "area",
        &format!(
            "{nav}{}key ArrowDown cmd\nkey Enter\ntype A\nkey Enter shift\ntype B\n",
            click(&page, "bio")
        ),
    );
    assert_eq!(
        value(&tree, "bio"),
        "Writes small tools.\nLikes plain text.\nA\nB",
        "Enter and Shift+Enter in a text area"
    );

    // The message box: Shift+Enter starts a line, Enter sends it.
    let to_message = format!("{nav}{}", click(&page, "message"));
    let tree = play(
        &dir,
        "draft",
        &format!("{to_message}type hi\nkey Enter shift\ntype yo\n"),
    );
    assert_eq!(
        value(&tree, "message"),
        "hi\nyo",
        "Shift+Enter in the message box"
    );
    assert_eq!(text(&tree, "sent-log"), "Nothing sent yet.");

    let tree = play(
        &dir,
        "send",
        &format!("{to_message}type hi\nkey Enter shift\ntype yo\nkey Enter\n"),
    );
    assert_eq!(text(&tree, "sent-0"), "hi\nyo", "Enter sends");
    assert_eq!(value(&tree, "message"), "", "the box is empty after it");
    assert_eq!(
        focused_key(&tree).as_deref(),
        Some("message"),
        "and keeps the focus"
    );

    // Enter with nothing written sends nothing.
    let tree = play(&dir, "empty", &format!("{to_message}key Enter\n"));
    assert_eq!(text(&tree, "sent-log"), "Nothing sent yet.");
}

/// A run that cannot play its steps ends with a failure and says why.
#[test]
#[ignore = "needs a display: scripts/key-smoke.sh"]
fn bad_steps_fail_the_run() {
    let dir = Scratch::new();
    let file: &Path = &dir.path("bad.steps");
    std::fs::write(file, "key Nope\n").expect("the steps");
    let run = gallery()
        .env("WEFT_SELF_DRIVE", file)
        .output()
        .expect("the gallery starts");
    assert!(!run.status.success());
    assert!(
        String::from_utf8_lossy(&run.stderr).contains("unknown key `Nope`"),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}
