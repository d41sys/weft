//! What assistive tools are given, with no window: the tree of roles, names and states, text
//! runs of fields, what is sent when little changed, live regions, and the requests a tool makes.

use accesskit::{
    Action, ActionData, ActionRequest, NodeId, Role as Ak, TextPosition, TextSelection, TreeId,
    TreeUpdate,
};
use serde_json::Value;
use weft_core::script::{self, Options};
use weft_core::{
    Cx, El, Live, Role, Runtime, announced, col, el, list, rich, row, span, text, text_area,
    text_field,
};

type Change = Box<dyn FnOnce(&mut Ui)>;

thread_local! {
    /// What the next press of `poke` does to the state.
    static CHANGES: std::cell::RefCell<Vec<Change>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Changes the app's state from outside, the way a network reply would.
fn change(rt: &mut Runtime<Ui>, f: impl FnOnce(&mut Ui) + 'static) {
    CHANGES.with(|c| c.borrow_mut().push(Box::new(f)));
    assert!(rt.press_key("poke"));
}

#[derive(Default)]
struct Ui {
    presses: u32,
    dark: bool,
    open: bool,
    name: String,
    notes: String,
    count: u32,
    links: Vec<String>,
    reply: Vec<String>,
    status: String,
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    col()
        .key("root")
        .w(320.0)
        .pad(16.0)
        .gap(8.0)
        .child(el().key("poke").size(1.0, 1.0).on_press(|s: &mut Ui| {
            for f in CHANGES.with(|c| std::mem::take(&mut *c.borrow_mut())) {
                f(s);
            }
        }))
        .child(text("Settings").key("title").role(Role::Heading))
        .child(
            row()
                .key("save")
                .role(Role::Button)
                .focusable()
                .size(80.0, 28.0)
                .on_press(|s: &mut Ui| s.presses += 1)
                .child(text("Save")),
        )
        .child(
            row()
                .key("dark")
                .role(Role::Switch)
                .label("Dark mode")
                .checked(s.dark)
                .focusable()
                .size(50.0, 30.0)
                .on_press(|s: &mut Ui| s.dark = !s.dark),
        )
        .child(
            row()
                .key("delete")
                .role(Role::Button)
                .label("Delete")
                .disabled(true)
                .size(80.0, 28.0)
                .on_press(|s: &mut Ui| s.presses += 100),
        )
        .child(
            row()
                .key("more")
                .role(Role::Button)
                .label("More")
                .expanded(s.open)
                .focusable()
                .size(80.0, 28.0)
                .on_press(|s: &mut Ui| s.open = !s.open),
        )
        .child(
            rich([
                span("Read "),
                span("the docs").link("https://example.com/docs"),
                span(" now."),
            ])
            .key("para")
            .on_link(|s: &mut Ui, _, url| s.links.push(url.to_string())),
        )
        .child(text(format!("{} saved", s.count)).key("count").w(120.0))
        .child(
            text_field("name")
                .w(260.0)
                .pad(6.0)
                .value(&s.name)
                .placeholder("Your name")
                .on_change(|s: &mut Ui, _, t| s.name = t.to_string()),
        )
        .child(
            text_area("notes")
                .w(120.0)
                .pad(6.0)
                .value(&s.notes)
                .on_change(|s: &mut Ui, _, t| s.notes = t.to_string()),
        )
        .child(text(&s.status).key("status").live(Live::Assertive))
        .child(
            col()
                .key("cards")
                .h(120.0)
                .scroll_y()
                .children((0..30).map(|i| {
                    el().key(format!("c{i}"))
                        .role(Role::Group)
                        .label(format!("card {i}"))
                        .h(40.0)
                })),
        )
        .child(col().key("box").h(160.0).scroll_y().child(list(
            "rows",
            10_000,
            |i| format!("r{i}"),
            |_: &Ui, _: &Cx, i| col().h(32.0).child(text(format!("row {i}"))),
        )))
        .child(
            col().key("reply").live(Live::Polite).children(
                s.reply
                    .iter()
                    .enumerate()
                    .map(|(i, b)| text(b.clone()).key(format!("b{i}"))),
            ),
        )
}

fn runtime() -> Runtime<Ui> {
    Runtime::new(Ui::default(), view, (360.0, 1200.0), 1.0, false)
}

/// A runtime with a tool attached that has been given the whole tree.
fn attached() -> (Runtime<Ui>, TreeUpdate) {
    let mut rt = runtime();
    rt.set_a11y_active(true);
    let first = rt
        .a11y_update()
        .expect("the first update is the whole tree");
    (rt, first)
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

fn id_of(rt: &mut Runtime<Ui>, key: &str) -> NodeId {
    NodeId(node(rt, key)["id"].as_u64().unwrap())
}

fn states(n: &Value) -> Vec<String> {
    n["states"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn request(action: Action, target: NodeId, data: Option<ActionData>) -> ActionRequest {
    ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: target,
        data,
    }
}

// ---- Roles, names, states ----

#[test]
fn roles_names_and_states_of_the_elements() {
    let (mut rt, first) = attached();
    assert!(
        first.tree.is_some(),
        "the first update carries the tree's info"
    );
    assert_eq!(first.nodes.iter().filter(|(id, _)| id.0 == 0).count(), 1);

    let title = node(&mut rt, "title");
    assert_eq!(title["role"], "heading");
    assert_eq!(title["name"], "Settings");

    // A button with no label is named by what is in it.
    let save = node(&mut rt, "save");
    assert_eq!(save["role"], "button");
    assert_eq!(save["name"], "Save");
    assert!(
        save["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "click")
    );
    assert!(
        save["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "focus")
    );

    let sw = node(&mut rt, "dark");
    assert_eq!(sw["role"], "switch");
    assert_eq!(sw["name"], "Dark mode");
    assert_eq!(states(&sw), ["unchecked"]);
    rt.press_key("dark");
    assert_eq!(states(&node(&mut rt, "dark")), ["checked"]);

    let del = node(&mut rt, "delete");
    assert_eq!(states(&del), ["disabled"]);
    assert!(
        !del["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "click")
    );

    let more = node(&mut rt, "more");
    assert_eq!(states(&more), ["collapsed"]);
    rt.press_key("more");
    assert_eq!(states(&node(&mut rt, "more")), ["expanded"]);

    // The focus is a state of the node that has it, and only of that one.
    assert!(rt.focus("save"));
    assert_eq!(states(&node(&mut rt, "save")), ["focused"]);
    assert_eq!(states(&node(&mut rt, "more")), ["expanded"]);
}

#[test]
fn a_paragraph_is_one_node_and_its_links_are_children() {
    let (mut rt, _) = attached();
    let para = node(&mut rt, "para");
    assert_eq!(para["role"], "label");
    assert_eq!(para["name"], "Read the docs now.");
    let kids = para["children"].as_array().unwrap();
    assert_eq!(kids.len(), 1);
    assert_eq!(kids[0]["role"], "link");
    assert_eq!(kids[0]["name"], "the docs");
    assert_eq!(kids[0]["url"], "https://example.com/docs");
    assert!(
        kids[0]["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "click")
    );
}

#[test]
fn a_field_is_a_text_input_with_its_value_selection_and_placeholder() {
    let (mut rt, _) = attached();
    let f = node(&mut rt, "name");
    assert_eq!(f["role"], "text-input");
    assert_eq!(f["value"], "");
    assert_eq!(f["placeholder"], "Your name");
    for a in [
        "set-value",
        "replace-selected-text",
        "set-text-selection",
        "focus",
    ] {
        assert!(
            f["actions"].as_array().unwrap().iter().any(|x| x == a),
            "{a}"
        );
    }
    assert_eq!(node(&mut rt, "notes")["role"], "multiline-text-input");
    assert!(states(&node(&mut rt, "notes")).contains(&"multiline".to_string()));

    rt.focus("name");
    rt.type_text("hello");
    let f = node(&mut rt, "name");
    assert_eq!(f["value"], "hello");
    assert!(f.get("placeholder").is_none());
    assert_eq!(f["selection"]["anchor"], serde_json::json!([0, 5]));
    assert_eq!(f["selection"]["focus"], serde_json::json!([0, 5]));
    rt.select_all();
    let f = node(&mut rt, "name");
    assert_eq!(f["selection"]["anchor"], serde_json::json!([0, 0]));
    assert_eq!(f["selection"]["focus"], serde_json::json!([0, 5]));
    assert!(states(&f).contains(&"focused".to_string()));
}

#[test]
fn rows_of_a_long_list_know_their_place_and_the_list_its_size() {
    let (mut rt, _) = attached();
    let list = node(&mut rt, "rows");
    assert_eq!(list["role"], "list");
    assert_eq!(list["set_size"], 10_000);
    let row = node(&mut rt, "r0");
    assert_eq!(row["role"], "list-item");
    assert_eq!(row["position"], 1);
    assert_eq!(row["set_size"], 10_000);
    assert_eq!(node(&mut rt, "r2")["position"], 3);

    // Far down, the rows built are others, and each knows where it is.
    let at = node(&mut rt, "box")["bounds"].clone();
    let (x, y) = (
        at["x"].as_f64().unwrap() as f32 + 20.0,
        at["y"].as_f64().unwrap() as f32 + 20.0,
    );
    assert!(rt.wheel(x, y, 0.0, -50_000.0));
    // The rows that came into view are built over a few frames; the tool is given them whole.
    rt.finish_rows();
    let tree = rt.tree();
    let first = find(&tree, "rows").unwrap()["list"]["first"]
        .as_u64()
        .unwrap();
    assert!(first > 100, "the list moved to row {first}");
    let row = node(&mut rt, &format!("r{first}"));
    assert_eq!(row["role"], "list-item");
    assert_eq!(row["position"], first + 1);
    assert_eq!(row["set_size"], 10_000);
    // Only what is built has nodes: the tool is not given 10 000 of them.
    let sent = rt.stats().a11y_nodes_sent;
    assert!(sent < 400, "{sent} nodes sent");
}

#[test]
fn rows_not_built_yet_are_not_given_to_the_tool() {
    let (mut rt, _) = attached();
    rt.set_row_budget(2);
    let at = node(&mut rt, "box")["bounds"].clone();
    let (x, y) = (
        at["x"].as_f64().unwrap() as f32 + 20.0,
        at["y"].as_f64().unwrap() as f32 + 20.0,
    );
    assert!(rt.wheel(x, y, 0.0, -50_000.0));
    rt.frame();
    let tree = rt.tree();
    let rows = find(&tree, "rows").unwrap();
    let kids = rows["children"].as_array().unwrap();
    let waiting = kids.iter().filter(|r| r["placeholder"] == true).count();
    let built = kids.len() - waiting;
    assert!(waiting > 0 && built > 0, "{waiting} waiting, {built} built");
    let given = node(&mut rt, "rows")["children"].as_array().unwrap().len();
    assert_eq!(given, built, "a placeholder has no node");
    rt.finish_rows();
    let tree = rt.tree();
    let all = find(&tree, "rows").unwrap()["children"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(
        node(&mut rt, "rows")["children"].as_array().unwrap().len(),
        all
    );
}

// ---- Text runs ----

/// The text runs of the field with the key, from the whole-tree update: for each, its text,
/// the length of each character, and where each starts, in window px.
struct Run {
    text: String,
    lengths: Vec<u8>,
    starts: Vec<f32>,
    widths: Vec<f32>,
    left: f64,
}

fn runs_of(update: &TreeUpdate, field: NodeId) -> Vec<Run> {
    let (_, f) = update
        .nodes
        .iter()
        .find(|(id, _)| *id == field)
        .expect("the field");
    f.children()
        .iter()
        .map(|c| {
            let (_, n) = update.nodes.iter().find(|(id, _)| id == c).expect("a run");
            assert_eq!(n.role(), Ak::TextRun);
            Run {
                text: n.value().unwrap_or_default().to_string(),
                lengths: n.character_lengths().to_vec(),
                starts: n
                    .character_positions()
                    .map(|p| p.to_vec())
                    .unwrap_or_default(),
                widths: n.character_widths().map(|p| p.to_vec()).unwrap_or_default(),
                left: n.bounds().unwrap().x0,
            }
        })
        .collect()
}

/// Types `text` in the field `name` and checks what a tool reads of it: character lengths that
/// are graphemes, and places that are where the caret goes as the arrow key steps through it.
fn check_runs(text: &str, graphemes: usize) {
    let mut rt = runtime();
    rt.focus("name");
    rt.paste_text(text);
    rt.set_a11y_active(true);
    let update = rt.a11y_update().unwrap();
    let field = id_of(&mut rt, "name");
    let runs = runs_of(&update, field);
    assert_eq!(runs.len(), 1, "one line");
    let run = &runs[0];
    assert_eq!(run.text, text);
    assert_eq!(run.lengths.len(), graphemes, "{text:?}");
    assert_eq!(
        run.lengths.iter().map(|&l| usize::from(l)).sum::<usize>(),
        text.len()
    );
    assert_eq!(run.starts.len(), graphemes);
    assert_eq!(run.widths.len(), graphemes);
    // Each character starts where the one before it ends.
    for i in 1..graphemes {
        let end = run.starts[i - 1] + run.widths[i - 1];
        assert!((run.starts[i] - end).abs() < 0.01, "{text:?} char {i}");
    }
    // The caret, moved one character at a time from the start, is where the run says.
    rt.key_down(&weft_core::KeyEvent::new("Home"));
    for i in 0..=graphemes {
        let caret = f64::from(rt.ime_cursor_rect().expect("a field takes text").x);
        let want = if i < graphemes {
            run.left + f64::from(run.starts[i])
        } else {
            run.left + f64::from(run.starts[i - 1] + run.widths[i - 1])
        };
        assert!(
            (caret - want).abs() < 0.6,
            "{text:?} char {i}: caret {caret}, run {want}"
        );
        rt.key_down(&weft_core::KeyEvent::new("ArrowRight"));
    }
}

#[test]
fn text_runs_count_vietnamese_letters_as_the_person_does() {
    // Precomposed letters.
    check_runs("Tiếng Việt", 10);
    // The same letters as a base and its marks: still ten.
    check_runs("Tie\u{302}\u{301}ng Vie\u{323}\u{302}t", 10);
}

#[test]
fn text_runs_count_an_emoji_sequence_as_one_character() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    assert_eq!(family.len(), 18);
    check_runs(&format!("a{family}b"), 3);
    check_runs("hi \u{1F44D}\u{1F3FD}!", 5);
    let mut rt = runtime();
    rt.focus("name");
    rt.paste_text(&format!("a{family}b"));
    rt.set_a11y_active(true);
    let update = rt.a11y_update().unwrap();
    let field = id_of(&mut rt, "name");
    let run = &runs_of(&update, field)[0];
    assert_eq!(run.lengths, [1, 18, 1]);
    assert!(run.widths[1] > 0.0, "the sequence is drawn");
}

#[test]
fn a_wrapped_area_has_a_run_for_each_line_and_all_of_its_text() {
    let text = "one two three four five six seven\nnew paragraph here";
    let mut rt = runtime();
    rt.focus("notes");
    rt.paste_text(text);
    rt.set_a11y_active(true);
    let update = rt.a11y_update().unwrap();
    let field = id_of(&mut rt, "notes");
    let runs = runs_of(&update, field);
    assert!(runs.len() >= 3, "{} runs", runs.len());
    let joined: String = runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        joined, text,
        "the runs together are the text, newline included"
    );
    for r in &runs {
        assert_eq!(
            r.lengths.iter().map(|&l| usize::from(l)).sum::<usize>(),
            r.text.len()
        );
    }
    // A hard break is part of the run it ends.
    assert!(runs.iter().any(|r| r.text.ends_with('\n')));
    // Lines go down the page.
    let tops: Vec<f64> = update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == Ak::TextRun)
        .map(|(_, n)| n.bounds().unwrap().y0)
        .collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
}

// ---- What is sent ----

#[test]
fn an_idle_frame_sends_nothing_and_builds_nothing() {
    let (mut rt, first) = attached();
    assert!(first.nodes.len() > 20);
    let st = rt.stats();
    assert_eq!(st.a11y_nodes_sent as usize, first.nodes.len());
    assert!(rt.a11y_update().is_none());
    rt.frame();
    assert!(rt.a11y_update().is_none());
    assert_eq!(rt.stats().a11y_nodes_sent, st.a11y_nodes_sent);
    assert_eq!(rt.stats().a11y_walks, st.a11y_walks);

    // Not even a blinking caret, which draws again and again.
    rt.focus("name");
    let focused = rt.a11y_update().expect("the focus moved");
    assert!(
        focused.nodes.is_empty(),
        "only the focus: {} nodes",
        focused.nodes.len()
    );
    let st = rt.stats();
    for _ in 0..90 {
        rt.advance(1.0 / 60.0);
        rt.frame();
        assert!(rt.a11y_update().is_none());
    }
    assert_eq!(rt.stats().a11y_nodes_sent, st.a11y_nodes_sent);
    assert_eq!(rt.stats().a11y_walks, st.a11y_walks, "nothing was walked");
}

#[test]
fn nothing_is_built_while_no_tool_is_attached() {
    let mut rt = runtime();
    rt.focus("name");
    rt.type_text("hello");
    rt.press_key("save");
    rt.advance(1.0);
    rt.frame();
    assert!(rt.a11y_update().is_none());
    assert!(rt.a11y_json().is_none());
    assert_eq!(rt.stats().a11y_walks, 0);
    assert_eq!(rt.stats().a11y_nodes_sent, 0);
    // A tool that comes later is given the whole tree as it is.
    rt.set_a11y_active(true);
    let update = rt.a11y_update().unwrap();
    assert!(update.tree.is_some());
    assert!(update.nodes.iter().any(|(_, n)| n.value() == Some("hello")));
    // And one that goes is forgotten.
    rt.set_a11y_active(false);
    rt.press_key("save");
    assert!(rt.a11y_update().is_none());
    rt.set_a11y_active(true);
    assert!(rt.a11y_update().unwrap().tree.is_some(), "whole again");
}

#[test]
fn changing_one_label_sends_that_node_alone() {
    let (mut rt, _) = attached();
    let count = id_of(&mut rt, "count");
    // The state changes, the view runs, and one text says something else.
    change(&mut rt, |s| s.count = 7);
    let update = rt.a11y_update().expect("a change");
    assert_eq!(
        update.nodes.len(),
        1,
        "{:?}",
        update.nodes.iter().map(|n| n.0).collect::<Vec<_>>()
    );
    assert_eq!(update.nodes[0].0, count);
    assert_eq!(update.nodes[0].1.value(), Some("7 saved"));
    assert!(update.tree.is_none(), "not the whole tree again");
    assert_eq!(rt.stats().a11y_walks, 2);
    assert!(rt.a11y_update().is_none());
}

#[test]
fn a_node_that_comes_makes_its_parent_change_too() {
    let (mut rt, _) = attached();
    change(&mut rt, |s| s.reply.push("hello".into()));
    let update = rt.a11y_update().unwrap();
    let reply = id_of(&mut rt, "reply");
    let ids: Vec<NodeId> = update.nodes.iter().map(|n| n.0).collect();
    assert!(ids.contains(&reply), "the parent lists the child");
    assert!(update.nodes.iter().any(|(_, n)| n.value() == Some("hello")));
    assert!(update.nodes.len() <= 3, "{} nodes", update.nodes.len());
}

// ---- Scrolling ----

#[test]
fn a_scroll_moves_the_bounds_of_what_is_in_the_view() {
    let (mut rt, _) = attached();
    let y0 = node(&mut rt, "c5")["bounds"]["y"].as_f64().unwrap();
    let view = node(&mut rt, "cards");
    assert!(
        view["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "scroll-down")
    );
    let (vx, vy) = (
        view["bounds"]["x"].as_f64().unwrap() as f32 + 10.0,
        view["bounds"]["y"].as_f64().unwrap() as f32 + 10.0,
    );
    assert!(rt.wheel(vx, vy, 0.0, -100.0));
    let update = rt.a11y_update().expect("the places changed");
    let y1 = node(&mut rt, "c5")["bounds"]["y"].as_f64().unwrap();
    assert_eq!(y1, y0 - 100.0);
    // Only what moved is sent: the cards, not the whole window.
    assert!(update.nodes.len() <= 33, "{} nodes", update.nodes.len());
    assert!(
        update
            .nodes
            .iter()
            .any(|(id, _)| *id == id_of(&mut rt, "c5"))
    );
}

// ---- Requests ----

#[test]
fn a_click_from_a_tool_runs_the_handler_a_press_does() {
    let (mut rt, _) = attached();
    let save = id_of(&mut rt, "save");
    let dark = id_of(&mut rt, "dark");
    let del = id_of(&mut rt, "delete");
    let link = NodeId(node(&mut rt, "para")["children"][0]["id"].as_u64().unwrap());
    assert!(rt.a11y_action(request(Action::Click, save, None)));
    assert_eq!(rt.state().presses, 1);
    // The same handler, so the same state: a switch toggles, a link opens, a disabled
    // element does nothing.
    assert!(rt.a11y_action(request(Action::Click, dark, None)));
    assert!(rt.state().dark);
    assert!(rt.a11y_action(request(Action::Click, link, None)));
    assert_eq!(rt.state().links, ["https://example.com/docs"]);
    assert!(!rt.a11y_action(request(Action::Click, del, None)));
    assert_eq!(rt.state().presses, 1);
    // And the tool is told what that did.
    let update = rt.a11y_update().unwrap();
    assert!(
        update
            .nodes
            .iter()
            .any(|(id, n)| *id == dark && n.toggled() == Some(accesskit::Toggled::True))
    );
}

#[test]
fn expand_and_collapse_press_the_element() {
    let (mut rt, _) = attached();
    let more = id_of(&mut rt, "more");
    assert!(
        !rt.a11y_action(request(Action::Collapse, more, None)),
        "it is closed"
    );
    assert!(rt.a11y_action(request(Action::Expand, more, None)));
    assert!(rt.state().open);
    assert!(rt.a11y_action(request(Action::Collapse, more, None)));
    assert!(!rt.state().open);
}

#[test]
fn a_focus_request_moves_the_focus() {
    let (mut rt, _) = attached();
    let name = id_of(&mut rt, "name");
    assert!(rt.a11y_action(request(Action::Focus, name, None)));
    assert_eq!(rt.focused().unwrap().as_str(), "name");
    let update = rt.a11y_update().unwrap();
    assert_eq!(update.focus, name);
    let del = id_of(&mut rt, "delete");
    assert!(!rt.a11y_action(request(Action::Focus, del, None)));
    assert_eq!(rt.focused().unwrap().as_str(), "name");
}

#[test]
fn a_tool_sets_the_value_of_a_field_and_its_selection() {
    let (mut rt, _) = attached();
    let name = id_of(&mut rt, "name");
    let set = |t: &str| Some(ActionData::Value(t.into()));
    assert!(rt.a11y_action(request(Action::SetValue, name, set("Nguyễn Văn A"))));
    assert_eq!(
        rt.state().name,
        "Nguyễn Văn A",
        "on_change ran, as for typing"
    );
    assert!(rt.a11y_action(request(Action::SetValue, name, set("Lê"))));
    assert_eq!(rt.state().name, "Lê");
    // The selection is two places in the runs.
    rt.a11y_update();
    let run = |n: usize| TextPosition {
        node: weft_run(name, 0),
        character_index: n,
    };
    let sel = TextSelection {
        anchor: run(0),
        focus: run(1),
    };
    assert!(rt.a11y_action(request(
        Action::SetTextSelection,
        name,
        Some(ActionData::SetTextSelection(sel))
    )));
    let tree = rt.tree();
    assert_eq!(
        find(&tree, "name").unwrap()["selection"],
        serde_json::json!([0, 1])
    );
    // Replacing the selection types over it.
    assert!(rt.a11y_action(request(Action::ReplaceSelectedText, name, set("Đ"))));
    assert_eq!(rt.state().name, "Đê");
    // The tool sees the new text and where the caret is.
    let update = rt.a11y_update().unwrap();
    assert!(update.nodes.iter().any(|(_, n)| n.value() == Some("Đê")));
    // A read-only or disabled thing refuses.
    let del = id_of(&mut rt, "delete");
    assert!(!rt.a11y_action(request(Action::SetValue, del, set("x"))));
}

/// The id of run `k` of the field `field` (see the module `a11y`: runs are the ids after it).
fn weft_run(field: NodeId, k: usize) -> NodeId {
    NodeId(field.0 + k as u64 + 1)
}

#[test]
fn scroll_into_view_and_scroll_by_page_from_a_tool() {
    let (mut rt, _) = attached();
    let c25 = id_of(&mut rt, "c25");
    let y0 = node(&mut rt, "c25")["bounds"]["y"].as_f64().unwrap();
    assert!(rt.a11y_action(request(Action::ScrollIntoView, c25, None)));
    rt.frame();
    rt.a11y_update();
    let y1 = node(&mut rt, "c25")["bounds"]["y"].as_f64().unwrap();
    assert!(y1 < y0, "{y1} < {y0}");
    let cards = id_of(&mut rt, "cards");
    let top = node(&mut rt, "cards")["bounds"]["y"].as_f64().unwrap();
    assert!(
        y1 >= top - 1.0 && y1 < top + 121.0,
        "c25 is in its view now"
    );
    assert!(rt.a11y_action(request(Action::ScrollUp, cards, None)));
    let y2 = node(&mut rt, "c25")["bounds"]["y"].as_f64().unwrap();
    assert!(y2 > y1);
}

// ---- Live regions ----

fn told(update: &Option<TreeUpdate>) -> Vec<(Live, String)> {
    update.as_ref().map(announced).unwrap_or_default()
}

#[test]
fn a_streamed_reply_is_told_by_its_blocks_not_its_letters() {
    let (mut rt, _) = attached();
    let mut all: Vec<(Live, String)> = Vec::new();
    let mut blocks: Vec<String> = Vec::new();
    // 200 appends of a letter each, a new paragraph every 40.
    for i in 0..200 {
        if i % 40 == 0 {
            blocks.push(String::new());
        }
        let letter = char::from(b'a' + (i % 26) as u8);
        blocks.last_mut().unwrap().push(letter);
        let b = blocks.clone();
        change(&mut rt, move |s| s.reply = b);
        all.extend(told(&rt.a11y_update()));
    }
    // The four that another followed are told once each, whole; the fifth waits.
    assert_eq!(all.len(), 4, "{all:?}");
    for (i, (live, text)) in all.iter().enumerate() {
        assert_eq!(*live, Live::Polite);
        assert_eq!(text, &blocks[i], "block {i}");
    }
    assert_eq!(rt.stats().a11y_announced, 4);
    let wait = rt.a11y_delay().expect("the last block waits");
    assert!(wait > 0.5 && wait <= 0.6001, "{wait}");

    // Not before it has been still for a moment, and then once.
    rt.advance(0.3);
    assert!(told(&rt.a11y_update()).is_empty());
    assert!(rt.a11y_delay().unwrap() < 0.31);
    rt.advance(0.4);
    let last = told(&rt.a11y_update());
    assert_eq!(last, [(Live::Polite, blocks[4].clone())]);
    assert!(rt.a11y_delay().is_none());
    rt.advance(5.0);
    assert!(told(&rt.a11y_update()).is_empty(), "never twice");
    assert_eq!(rt.stats().a11y_announced, 5);
}

#[test]
fn a_block_that_keeps_changing_is_not_told_until_it_stops() {
    let (mut rt, _) = attached();
    for i in 0..10 {
        change(&mut rt, move |s| s.reply = vec!["x".repeat(i + 1)]);
        assert!(told(&rt.a11y_update()).is_empty());
        rt.advance(0.4);
        assert!(told(&rt.a11y_update()).is_empty(), "still changing at {i}");
    }
    rt.advance(0.3);
    assert_eq!(told(&rt.a11y_update()), [(Live::Polite, "x".repeat(10))]);
}

#[test]
fn a_text_that_is_a_live_region_is_told_when_it_settles_and_not_at_first() {
    let mut rt = runtime();
    change(&mut rt, |s| s.status = "Ready".into());
    rt.set_a11y_active(true);
    // What is there when the tool attaches is not told.
    let first = rt.a11y_update();
    assert!(told(&first).is_empty());
    rt.advance(2.0);
    assert!(told(&rt.a11y_update()).is_empty());

    change(&mut rt, |s| s.status = "Saved".into());
    assert!(told(&rt.a11y_update()).is_empty());
    rt.advance(0.7);
    assert_eq!(
        told(&rt.a11y_update()),
        [(Live::Assertive, "Saved".to_string())]
    );
    // Every telling is a node that comes and then goes, so the tool reads it once and the
    // tree does not fill with them.
    let gone = rt.a11y_update().expect("the node of the announcement goes");
    assert_eq!(gone.nodes.len(), 1, "only the root, without it");
    assert!(rt.a11y_update().is_none());
}

#[test]
fn what_is_not_a_live_region_is_never_told() {
    let (mut rt, _) = attached();
    change(&mut rt, |s| s.count = 3);
    rt.advance(5.0);
    assert!(told(&rt.a11y_update()).is_empty());
    assert_eq!(rt.stats().a11y_announced, 0);
}

#[test]
fn updating_an_earlier_live_block_does_not_reannounce_unchanged_trailing_blocks() {
    let mut rt = runtime();
    change(&mut rt, |s| {
        s.reply = vec!["alpha".into(), "beta".into(), "gamma".into()];
    });
    rt.set_a11y_active(true);
    assert!(told(&rt.a11y_update()).is_empty());

    change(&mut rt, |s| s.reply[0] = "ALPHA".into());
    assert_eq!(
        told(&rt.a11y_update()),
        [(Live::Polite, "ALPHA".to_string())]
    );
    assert!(rt.a11y_delay().is_none());
    rt.advance(2.0);
    assert!(told(&rt.a11y_update()).is_empty());
}

// ---- Scripts ----

fn run_script(rt: &mut Runtime<Ui>, source: &str) -> Result<(), String> {
    let opts = Options::new("a11y.weft", std::env::temp_dir());
    script::run(rt, source, &opts)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[test]
fn a_script_reads_the_tree_a_tool_has() {
    let mut rt = runtime();
    let script = "\
a11y on
expect-a11y title role = heading
expect-a11y title name = Settings
expect-a11y dark role = switch
expect-a11y dark states = unchecked
press dark
expect-a11y dark states contains checked
expect-a11y delete states contains disabled
expect-a11y more actions contains click
expect-a11y r3 position = 4
expect-a11y rows set_size = 10000
focus name
type Việt
expect-a11y name value = Việt
expect-a11y name states contains focused
";
    run_script(&mut rt, script).unwrap();
}

#[test]
fn a_script_that_expects_the_wrong_thing_says_what_the_tool_has() {
    let mut rt = runtime();
    let err = run_script(&mut rt, "a11y on\nexpect-a11y dark role = button\n").unwrap_err();
    assert!(err.contains("a11y.weft:2"), "{err}");
    assert!(
        err.contains("dark.role") && err.contains("\"switch\""),
        "{err}"
    );
    let err = run_script(&mut rt, "expect-a11y dark role = switch\n");
    // a11y was left on by the script above: the runtime keeps its tool.
    assert!(err.is_ok());
    let mut rt = runtime();
    let err = run_script(&mut rt, "expect-a11y dark role = switch\n").unwrap_err();
    assert!(err.contains("a11y on"), "{err}");
    let err = run_script(&mut rt, "a11y on\nexpect-a11y dark colour = red\n").unwrap_err();
    assert!(err.contains("not a field"), "{err}");
    let err = run_script(&mut rt, "a11y on\nexpect-a11y nothing role = button\n").unwrap_err();
    assert!(err.contains("nothing"), "{err}");
}

#[test]
fn a_script_dumps_the_tree_to_a_file() {
    let mut rt = runtime();
    let path = std::env::temp_dir().join(format!("weft-a11y-{}.json", std::process::id()));
    let script = format!("a11y on\na11y {}\n", path.display());
    run_script(&mut rt, &script).unwrap();
    let dump: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(dump["role"], "window");
    assert_eq!(find(&dump, "save").unwrap()["role"], "button");
    assert_eq!(
        find(&dump, "name").unwrap()["children"][0]["role"],
        "text-run"
    );
}
