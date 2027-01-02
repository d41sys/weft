//! What an element can say to assistive tools beyond its role and name: landmarks, heading levels,
//! what a thing is and what it opens, the elements it points to, custom actions, what is left
//! out, a disabled thing that can still be reached, the places of the items of a feed, scroll
//! bars, and words told with no element.

use accesskit::{Action, ActionData, ActionRequest, AriaCurrent, NodeId, TreeId, TreeUpdate};
use serde_json::Value;
use weft_core::script::{self, Options};
use weft_core::{
    Autocomplete, Current, Cx, El, KeyEvent, Live, Popup, Role, Runtime, announced, col, el, list,
    row, text, text_field,
};

#[derive(Default)]
struct Ui {
    log: Vec<String>,
    /// How many times the disabled button was pressed.
    pressed: u32,
}

fn view(_: &Ui, _: &Cx) -> El<Ui> {
    col()
        .key("root")
        .w(360.0)
        .gap(8.0)
        .child(col().key("head").role(Role::Banner).child(text("Mail")))
        .child(
            col()
                .key("main")
                .role(Role::Main)
                .gap(8.0)
                .child(text("Inbox").key("h1").heading_level(1))
                .child(text("Today").key("h3").heading_level(3))
                .child(text("Plain").key("hplain").role(Role::Heading))
                .child(
                    row()
                        .key("search-box")
                        .role(Role::Search)
                        .label("Search mail")
                        .child(
                            text_field("query")
                                .w(200.0)
                                .pad(4.0)
                                .labelled_by("query-label")
                                .described_by("query-help")
                                .autocomplete(Autocomplete::List)
                                .controls("results"),
                        )
                        .child(text("Find in mail").key("query-label"))
                        .child(text("Type a name").key("query-help")),
                )
                .child(
                    col()
                        .key("results")
                        .role(Role::Region)
                        .label("Results")
                        .child(text("Nothing yet")),
                )
                .child(
                    row()
                        .key("menu-button")
                        .role(Role::Button)
                        .label("Sort")
                        .focusable()
                        .size(80.0, 28.0)
                        .has_popup(Popup::Menu)
                        .controls("results")
                        .controls("no-such-key")
                        .on_press(|_: &mut Ui| {}),
                )
                .child(
                    row()
                        .key("message")
                        .role(Role::ListItem)
                        .role_description("message")
                        .focusable()
                        .size(200.0, 28.0)
                        .a11y_action("Archive", |s: &mut Ui| s.log.push("archive".into()))
                        .a11y_action_with("Reply", |s: &mut Ui, _| s.log.push("reply".into()))
                        .child(text("Hello")),
                )
                .child(
                    row()
                        .key("off-limits")
                        .role(Role::Button)
                        .label("Archive")
                        .disabled(true)
                        .a11y_action("Archive", |s: &mut Ui| s.log.push("never".into()))
                        .size(80.0, 28.0),
                )
                .child(
                    el().key("flourish")
                        .size(40.0, 40.0)
                        .a11y_hidden(true)
                        .child(text("Decoration").key("flourish-text")),
                )
                .child(
                    row()
                        .key("delete")
                        .role(Role::Button)
                        .label("Delete")
                        .describe("Nothing is selected")
                        .disabled(true)
                        .focus_when_disabled()
                        .size(80.0, 28.0)
                        .on_press(|s: &mut Ui| s.pressed += 1),
                )
                .child(
                    row()
                        .key("after-delete")
                        .role(Role::Button)
                        .label("After")
                        .focusable()
                        .size(80.0, 28.0)
                        .on_press(|_: &mut Ui| {}),
                )
                .child(
                    row()
                        .key("star")
                        .role(Role::Button)
                        .tooltip("Star this message")
                        .focusable()
                        .size(28.0, 28.0)
                        .on_press(|_: &mut Ui| {}),
                )
                .child(
                    row()
                        .key("star-named")
                        .role(Role::Button)
                        .label("Favourite")
                        .tooltip("Mark as favourite")
                        .focusable()
                        .size(28.0, 28.0)
                        .on_press(|_: &mut Ui| {}),
                ),
        )
        .child(
            col()
                .key("quiet")
                .role(Role::Alert)
                .live(Live::Off)
                .child(text("Never told").key("quiet-text")),
        )
        .child(
            col()
                .key("foot")
                .role(Role::ContentInfo)
                .child(text("2026")),
        )
}

fn attached() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (400.0, 900.0), 1.0, false);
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

fn node<S: 'static>(rt: &mut Runtime<S>, key: &str) -> Value {
    let tree = rt.a11y_json().expect("a tool is attached");
    find(&tree, key).unwrap_or_else(|| panic!("no node with the key {key}"))
}

fn names(n: &Value, field: &str) -> Vec<String> {
    n[field]
        .as_array()
        .map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

fn has(n: &Value, field: &str, what: &str) -> bool {
    names(n, field).iter().any(|s| s == what)
}

fn ask<S: 'static>(
    rt: &mut Runtime<S>,
    action: Action,
    key: &str,
    data: Option<ActionData>,
) -> bool {
    let target_node = NodeId(node(rt, key)["id"].as_u64().unwrap());
    rt.a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node,
        data,
    })
}

#[test]
fn landmarks_reach_the_tool_with_their_own_roles() {
    let mut rt = attached();
    for (key, role) in [
        ("head", "banner"),
        ("main", "main"),
        ("search-box", "search"),
        ("results", "region"),
        ("foot", "content-info"),
    ] {
        assert_eq!(node(&mut rt, key)["role"], role, "{key}");
    }
    assert_eq!(node(&mut rt, "results")["name"], "Results");
}

#[test]
fn a_heading_has_its_level_and_one_with_none_is_level_two() {
    let mut rt = attached();
    assert_eq!(node(&mut rt, "h1")["role"], "heading");
    assert_eq!(node(&mut rt, "h1")["level"], 1);
    assert_eq!(node(&mut rt, "h3")["level"], 3);
    assert_eq!(node(&mut rt, "hplain")["level"], 2);
    // Only a heading has a level it was not given.
    assert!(node(&mut rt, "message").get("level").is_none());
}

#[test]
fn what_a_thing_is_and_what_it_opens_reach_the_tool() {
    let mut rt = attached();
    let message = node(&mut rt, "message");
    assert_eq!(message["role"], "list-item");
    assert_eq!(message["role_description"], "message");
    let button = node(&mut rt, "menu-button");
    assert_eq!(button["popup"], "menu");
    assert_eq!(node(&mut rt, "query")["autocomplete"], "list");
}

#[test]
fn a_node_points_at_the_nodes_whose_keys_it_gave() {
    let mut rt = attached();
    let query = node(&mut rt, "query");
    assert_eq!(names(&query, "labelled_by"), ["query-label"]);
    assert_eq!(names(&query, "described_by"), ["query-help"]);
    assert_eq!(names(&query, "controls"), ["results"]);
    // A key that names nothing the tool has points at nothing.
    let button = node(&mut rt, "menu-button");
    assert_eq!(names(&button, "controls"), ["results"]);
    // What does not say it has no relation at all.
    assert!(node(&mut rt, "results").get("controls").is_none());
}

#[test]
fn custom_actions_are_listed_and_each_runs_its_own_handler() {
    let mut rt = attached();
    let message = node(&mut rt, "message");
    assert_eq!(names(&message, "custom_actions"), ["Archive", "Reply"]);
    assert!(has(&message, "actions", "custom-action"));

    assert!(ask(
        &mut rt,
        Action::CustomAction,
        "message",
        Some(ActionData::CustomAction(1))
    ));
    assert!(ask(
        &mut rt,
        Action::CustomAction,
        "message",
        Some(ActionData::CustomAction(0))
    ));
    // One that is not there is refused, and so is a request with no number.
    assert!(!ask(
        &mut rt,
        Action::CustomAction,
        "message",
        Some(ActionData::CustomAction(2))
    ));
    assert!(!ask(
        &mut rt,
        Action::CustomAction,
        "message",
        Some(ActionData::CustomAction(-1))
    ));
    assert!(!ask(&mut rt, Action::CustomAction, "message", None));
    assert_eq!(rt.state().log, ["reply", "archive"]);
}

#[test]
fn a_disabled_element_lists_its_custom_actions_but_runs_none() {
    let mut rt = attached();
    let n = node(&mut rt, "off-limits");
    assert_eq!(names(&n, "custom_actions"), ["Archive"]);
    assert!(!has(&n, "actions", "custom-action"));
    assert!(!ask(
        &mut rt,
        Action::CustomAction,
        "off-limits",
        Some(ActionData::CustomAction(0))
    ));
    assert!(rt.state().log.is_empty());
}

#[test]
fn what_is_hidden_is_marked_and_what_is_in_it_is_not_given() {
    let mut rt = attached();
    let n = node(&mut rt, "flourish");
    assert!(has(&n, "states", "hidden"));
    assert!(n.get("children").is_none());
    let tree = rt.a11y_json().unwrap();
    assert!(find(&tree, "flourish-text").is_none());
    // Nothing else is hidden.
    assert!(!has(&node(&mut rt, "message"), "states", "hidden"));
}

#[test]
fn an_element_with_no_name_takes_its_tooltip_and_a_label_wins() {
    let mut rt = attached();
    assert_eq!(node(&mut rt, "star")["name"], "Star this message");
    assert_eq!(node(&mut rt, "star-named")["name"], "Favourite");
}

#[test]
fn a_disabled_element_can_stay_in_the_tab_order_and_still_does_nothing() {
    let mut rt = attached();
    let n = node(&mut rt, "delete");
    assert!(has(&n, "states", "disabled"));
    assert!(has(&n, "actions", "focus"));
    assert!(!has(&n, "actions", "click"));
    assert_eq!(n["description"], "Nothing is selected");
    // A disabled element that did not ask is out of the order and refuses the focus.
    assert!(!has(&node(&mut rt, "off-limits"), "actions", "focus"));
    assert!(!ask(&mut rt, Action::Focus, "off-limits", None));

    // Tab goes from the button before it to it, and on to the one after.
    assert!(rt.focus("menu-button"));
    let mut seen = Vec::new();
    for _ in 0..3 {
        rt.key_down(&KeyEvent::new("Tab"));
        seen.push(rt.focused().map(|k| k.as_str().to_string()));
    }
    assert_eq!(
        seen,
        [
            Some("message".to_string()),
            Some("delete".to_string()),
            Some("after-delete".to_string())
        ]
    );
    // The tool sees the focus on it, disabled.
    assert!(rt.focus("delete"));
    let n = node(&mut rt, "delete");
    assert!(has(&n, "states", "focused") && has(&n, "states", "disabled"));

    // A key that presses does not, and neither does the tool.
    rt.key_down(&KeyEvent::new("Enter"));
    rt.key_down(&KeyEvent::new(" "));
    assert!(!ask(&mut rt, Action::Click, "delete", None));
    assert_eq!(rt.state().pressed, 0);

    // A tool can ask for the focus by name.
    assert!(rt.focus("menu-button"));
    assert!(ask(&mut rt, Action::Focus, "delete", None));
    assert_eq!(rt.focused().unwrap().as_str(), "delete");
}

fn told(update: &Option<TreeUpdate>) -> Vec<(Live, String)> {
    announced(update.as_ref().expect("an update"))
}

#[test]
fn words_told_with_no_element_reach_the_tool_and_a_quiet_one_says_nothing() {
    let mut rt = attached();
    rt.announce("Message sent", Live::Polite);
    rt.announce("Connection lost", Live::Assertive);
    rt.announce("Not for you", Live::Off);
    rt.announce("", Live::Polite);
    assert_eq!(
        told(&rt.a11y_update()),
        [
            (Live::Polite, "Message sent".to_string()),
            (Live::Assertive, "Connection lost".to_string()),
        ]
    );
    // They are told once: the update after takes the messages out and tells nothing.
    assert!(told(&rt.a11y_update()).is_empty());
}

#[test]
fn nothing_is_kept_for_a_tool_that_is_not_attached() {
    let mut rt = Runtime::new(Ui::default(), view, (400.0, 900.0), 1.0, false);
    rt.announce("Too early", Live::Polite);
    rt.set_a11y_active(true);
    let first = rt.a11y_update();
    assert!(told(&first).is_empty());
}

#[test]
fn an_alert_that_is_set_off_is_not_told_when_it_changes() {
    #[derive(Default)]
    struct S {
        said: String,
    }
    fn v(s: &S, _: &Cx) -> El<S> {
        col()
            .child(
                el().key("poke")
                    .size(1.0, 1.0)
                    .on_press(|s: &mut S| s.said = format!("{}!", s.said)),
            )
            .child(text(&s.said).key("loud").role(Role::Alert))
            .child(text(&s.said).key("quiet").role(Role::Alert).live(Live::Off))
    }
    let mut rt = Runtime::new(S::default(), v, (200.0, 100.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");
    assert!(rt.press_key("poke"));
    // The settle time of a block passes: the alert is told, once, and the other is not.
    rt.advance(2.0);
    let said = told(&rt.a11y_update());
    assert_eq!(said, [(Live::Assertive, "!".to_string())]);
}

#[test]
fn a_script_can_expect_what_the_new_setters_said() {
    let mut rt = Runtime::new(Ui::default(), view, (400.0, 900.0), 1.0, false);
    let source = "\
a11y on
expect-a11y h3 level = 3
expect-a11y hplain level = 2
expect-a11y message role_description = message
expect-a11y message custom_actions contains Reply
expect-a11y message actions contains custom-action
expect-a11y menu-button popup = menu
expect-a11y query autocomplete = list
expect-a11y query labelled_by contains query-label
expect-a11y query controls = results
expect-a11y flourish states contains hidden
expect-a11y delete states contains disabled
expect-a11y delete actions contains focus
";
    let opts = Options::new("semantics.weft", std::env::temp_dir());
    script::run(&mut rt, source, &opts).unwrap();
}

// ---- A feed ----

#[derive(Default)]
struct Feed {
    /// Which rows are the day dividers.
    dividers: Vec<usize>,
    rows: usize,
}

fn feed_view(s: &Feed, _: &Cx) -> El<Feed> {
    let dividers = s.dividers.clone();
    let items = s.rows - s.dividers.len();
    col().key("root").h(400.0).w(300.0).child(
        list(
            "feed",
            s.rows,
            |i| format!("row{i}"),
            |s: &Feed, _: &Cx, i| {
                if s.dividers.contains(&i) {
                    text(format!("Day {i}")).heading_level(2)
                } else {
                    text(format!("Message {i}")).h(24.0)
                }
            },
        )
        .role(Role::Feed)
        .label("Conversation")
        .a11y_items(items, move |row| {
            if dividers.contains(&row) {
                None
            } else {
                Some(row - dividers.iter().filter(|&&d| d < row).count())
            }
        }),
    )
}

#[test]
fn a_feed_counts_its_items_and_not_its_headings() {
    let mut rt = Runtime::new(
        Feed {
            dividers: vec![0, 3],
            rows: 6,
        },
        feed_view,
        (320.0, 420.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");
    let feed = node(&mut rt, "feed");
    assert_eq!(feed["role"], "feed");
    assert_eq!(feed["name"], "Conversation");
    assert_eq!(feed["set_size"], 4);
    // Rows 1, 2, 4 and 5 are items 1 to 4 of 4; the dividers have no place.
    for (row, position) in [(1, 1), (2, 2), (4, 3), (5, 4)] {
        let n = node(&mut rt, &format!("row{row}"));
        assert_eq!(n["position"], position, "row {row}");
        assert_eq!(n["set_size"], 4, "row {row}");
    }
    for row in [0, 3] {
        let n = node(&mut rt, &format!("row{row}"));
        assert_eq!(n["role"], "heading");
        assert!(n.get("position").is_none() && n.get("set_size").is_none());
    }
}

// ---- Scroll bars ----

#[derive(Default)]
struct Scrolled;

fn scrolled_view(_: &Scrolled, _: &Cx) -> El<Scrolled> {
    col()
        .key("root")
        .w(300.0)
        .child(
            col()
                .key("tall")
                .h(100.0)
                .scroll_y()
                .children((0..20).map(|i| text(format!("Line {i}")).h(20.0))),
        )
        .child(
            col()
                .key("short")
                .h(100.0)
                .scroll_y()
                .child(text("One line")),
        )
}

#[test]
fn a_scroll_area_with_more_to_see_has_a_scroll_bar_node_and_it_scrolls_the_area() {
    let mut rt = Runtime::new(Scrolled, scrolled_view, (320.0, 300.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");
    let area = node(&mut rt, "tall");
    assert_eq!(area["role"], "scroll-view");
    let bars: Vec<&Value> = area["children"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["role"] == "scroll-bar")
        .collect();
    assert_eq!(bars.len(), 1);
    let bar = bars[0].clone();
    assert!(has(&bar, "states", "vertical"));
    assert_eq!(bar["min"], 0.0);
    assert_eq!(bar["now"], 0.0);
    let max = bar["max"].as_f64().unwrap();
    assert!(max > 250.0 && max < 320.0, "{max}");
    assert!(has(&bar, "actions", "scroll-down") && has(&bar, "actions", "scroll-up"));

    // A scroll down asked of the bar moves the area, and the bar reports where it is.
    assert!(rt.a11y_action(ActionRequest {
        action: Action::ScrollDown,
        target_tree: TreeId::ROOT,
        target_node: NodeId(bar["id"].as_u64().unwrap()),
        data: None,
    }));
    rt.a11y_update();
    let area = node(&mut rt, "tall");
    let bar = area["children"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["role"] == "scroll-bar")
        .unwrap()
        .clone();
    assert!(bar["now"].as_f64().unwrap() > 0.0);

    // An area with nothing past its edge has no bar.
    assert!(
        node(&mut rt, "short")
            .get("children")
            .and_then(|c| c.as_array())
            .is_none_or(|c| c.iter().all(|c| c["role"] != "scroll-bar"))
    );
}

// ---- Hidden leaks & typed Current ----

#[test]
fn hidden_decorative_children_do_not_leak_into_parent_name() {
    #[derive(Default)]
    struct S;

    fn v(_: &S, _: &Cx) -> El<S> {
        col()
            .key("root")
            .w(300.0)
            .child(
                row()
                    .key("save-btn")
                    .role(Role::Button)
                    .on_press(|_: &mut S| {})
                    .child(text("NEW").a11y_hidden(true))
                    .child(row().a11y_hidden(true).child(text("99+")))
                    .child(text("Save")),
            )
            .child(
                row()
                    .key("docs-link")
                    .role(Role::Link)
                    .on_press(|_: &mut S| {})
                    .child(text("*").a11y_hidden(true))
                    .child(text("Guide")),
            )
            .child(
                row()
                    .key("all-hidden")
                    .role(Role::Button)
                    .on_press(|_: &mut S| {})
                    .child(text("Badge").a11y_hidden(true)),
            )
    }

    let mut rt = Runtime::new(S, v, (320.0, 200.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");

    let save = node(&mut rt, "save-btn");
    assert_eq!(save["name"], "Save");
    assert!(save.get("children").is_none());

    let docs = node(&mut rt, "docs-link");
    assert_eq!(docs["name"], "Guide");

    let all_hidden = node(&mut rt, "all-hidden");
    assert!(all_hidden.get("name").is_none());
}

#[test]
fn hidden_live_regions_and_hidden_live_children_do_not_announce() {
    #[derive(Default)]
    struct S {
        count: u32,
        msg: String,
    }

    fn v(s: &S, _: &Cx) -> El<S> {
        col()
            .key("root")
            .w(300.0)
            .child(el().key("bump").size(1.0, 1.0).on_press(|s: &mut S| {
                s.count += 1;
                s.msg = format!("msg {}", s.count);
            }))
            .child(
                text(&s.msg)
                    .key("hidden-alert")
                    .role(Role::Alert)
                    .a11y_hidden(true),
            )
            .child(
                text(&s.msg)
                    .key("hidden-status")
                    .role(Role::Status)
                    .a11y_hidden(true),
            )
            .child(
                col()
                    .key("hidden-polite")
                    .live(Live::Polite)
                    .a11y_hidden(true)
                    .child(text(&s.msg)),
            )
            .child(
                col()
                    .key("hidden-wrap")
                    .a11y_hidden(true)
                    .child(text(&s.msg).key("nested-alert").role(Role::Alert)),
            )
            .child(
                col().key("visible-live").live(Live::Polite).child(
                    row()
                        .child(text("DECOR").a11y_hidden(true))
                        .child(text(&s.msg)),
                ),
            )
    }

    let mut rt = Runtime::new(S::default(), v, (320.0, 200.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");

    assert!(rt.press_key("bump"));
    // Hidden immediate alerts/statuses must stay silent right away; visible polite waits to settle.
    assert!(told(&rt.a11y_update()).is_empty());
    rt.advance(1.0);
    let said = told(&rt.a11y_update());
    assert_eq!(said, [(Live::Polite, "msg 1".to_string())]);
}

#[test]
fn a_live_region_that_was_hidden_says_what_changed_when_it_shows() {
    fn v(shown: &Option<bool>, _: &Cx) -> El<Option<bool>> {
        let words = if shown.is_some() { "Saved" } else { "idle" };
        let region = text(words).key("note").live(Live::Polite);
        col().child(region.a11y_hidden(*shown != Some(true)))
    }
    let mut rt = Runtime::new(None, v, (320.0, 200.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");
    let mut show = |to: bool| {
        rt.update(|s, _| *s = Some(to));
        let mut said = Vec::new();
        for _ in 0..2 {
            let update = rt.a11y_update();
            said.extend(update.as_ref().map(announced).unwrap_or_default());
            rt.advance(1.0);
        }
        said
    };
    assert!(show(false).is_empty(), "a hidden region is silent");
    assert_eq!(show(true), [(Live::Polite, "Saved".to_string())]);
}

#[test]
fn hidden_nodes_carry_hidden_state_and_suppress_all_actions() {
    #[derive(Default)]
    struct S {
        hits: u32,
    }

    fn v(_: &S, _: &Cx) -> El<S> {
        col()
            .key("root")
            .w(300.0)
            .child(
                row()
                    .key("hidden-btn")
                    .role(Role::Button)
                    .label("Hidden action")
                    .focusable()
                    .expanded(false)
                    .range(1.0, 0.0, 10.0, 1.0)
                    .on_press(|s: &mut S| s.hits += 1)
                    .on_adjust(|s: &mut S, _| s.hits += 1)
                    .a11y_action("Run", |s: &mut S| s.hits += 1)
                    .a11y_hidden(true)
                    .size(80.0, 28.0),
            )
            .child(
                col()
                    .key("hidden-scroll")
                    .h(60.0)
                    .scroll_y()
                    .a11y_hidden(true)
                    .children((0..10).map(|i| text(format!("Row {i}")).h(20.0))),
            )
            .child(
                text_field("hidden-field")
                    .w(160.0)
                    .pad(4.0)
                    .a11y_hidden(true),
            )
    }

    let mut rt = Runtime::new(S::default(), v, (320.0, 260.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");

    for key in ["hidden-btn", "hidden-scroll", "hidden-field"] {
        let n = node(&mut rt, key);
        assert!(has(&n, "states", "hidden"), "{key} must carry hidden state");
        assert!(
            names(&n, "actions").is_empty(),
            "{key} must expose no actions, got {:?}",
            names(&n, "actions")
        );
        assert!(
            n.get("children").is_none(),
            "{key} must not expose children"
        );
    }

    assert!(!ask(&mut rt, Action::Click, "hidden-btn", None));
    assert!(!ask(&mut rt, Action::Focus, "hidden-btn", None));
    assert!(!ask(&mut rt, Action::ScrollIntoView, "hidden-btn", None));
    assert!(!ask(&mut rt, Action::Expand, "hidden-btn", None));
    assert!(!ask(&mut rt, Action::Increment, "hidden-btn", None));
    assert!(!ask(
        &mut rt,
        Action::CustomAction,
        "hidden-btn",
        Some(ActionData::CustomAction(0))
    ));
    assert!(!ask(&mut rt, Action::ScrollDown, "hidden-scroll", None));
    assert!(!ask(&mut rt, Action::Focus, "hidden-field", None));
    assert!(!ask(
        &mut rt,
        Action::SetValue,
        "hidden-field",
        Some(ActionData::Value("abc".into()))
    ));
    assert_eq!(rt.state().hits, 0);
}

#[test]
fn current_kind_maps_all_variants_and_preserves_current_state() {
    #[derive(Default)]
    struct S;

    fn v(_: &S, _: &Cx) -> El<S> {
        col()
            .key("root")
            .w(300.0)
            .child(text("Default").key("cur-default").current())
            .child(text("Page").key("cur-page").current_kind(Current::Page))
            .child(text("Step").key("cur-step").current_kind(Current::Step))
            .child(
                text("Location")
                    .key("cur-location")
                    .current_kind(Current::Location),
            )
            .child(text("Date").key("cur-date").current_kind(Current::Date))
            .child(text("Time").key("cur-time").current_kind(Current::Time))
            .child(text("Item").key("cur-item").current_kind(Current::Item))
            .child(text("Plain").key("cur-none"))
    }

    let mut rt = Runtime::new(S, v, (320.0, 260.0), 1.0, false);
    let update = rt.a11y_tree_update();
    let ak_by_id: std::collections::HashMap<u64, &accesskit::Node> =
        update.nodes.iter().map(|(id, n)| (id.0, n)).collect();

    for (key, expected_str, expected_ak) in [
        ("cur-default", "page", AriaCurrent::Page),
        ("cur-page", "page", AriaCurrent::Page),
        ("cur-step", "step", AriaCurrent::Step),
        ("cur-location", "location", AriaCurrent::Location),
        ("cur-date", "date", AriaCurrent::Date),
        ("cur-time", "time", AriaCurrent::Time),
        ("cur-item", "item", AriaCurrent::True),
    ] {
        let n = node(&mut rt, key);
        assert!(
            has(&n, "states", "current"),
            "{key} must preserve `current` in states"
        );
        assert_eq!(n["current"], expected_str, "{key}");
        let id = n["id"].as_u64().unwrap();
        assert_eq!(ak_by_id[&id].aria_current(), Some(expected_ak), "{key}");
    }

    let plain = node(&mut rt, "cur-none");
    assert!(!has(&plain, "states", "current"));
    assert!(plain.get("current").is_none());
    let plain_id = plain["id"].as_u64().unwrap();
    assert_eq!(ak_by_id[&plain_id].aria_current(), None);

    let source = "\
a11y on
expect-a11y cur-default states contains current
expect-a11y cur-default current = page
expect-a11y cur-step states contains current
expect-a11y cur-step current = step
expect-a11y cur-location states contains current
expect-a11y cur-location current = location
expect-a11y cur-date current = date
expect-a11y cur-time current = time
expect-a11y cur-item current = item
";
    let opts = Options::new("current.weft", std::env::temp_dir());
    script::run(&mut rt, source, &opts).unwrap();
}

/// What a region says: a status in it, and a live region of its own in it.
#[derive(Default)]
struct Notes {
    status: Option<&'static str>,
    own: Option<&'static str>,
}

/// What is told for `change`, made while a tool is attached, and for what follows from it.
fn told_for(change: impl FnOnce(&mut Notes)) -> Vec<(Live, String)> {
    fn v(s: &Notes, _: &Cx) -> El<Notes> {
        col()
            .live(Live::Polite)
            .child(text("Notes"))
            .children(s.status.map(|t| row().role(Role::Status).child(text(t))))
            .children(s.own.map(|t| row().live(Live::Assertive).child(text(t))))
    }
    let mut rt = Runtime::new(Notes::default(), v, (300.0, 200.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the tree");
    rt.update(|s, _| change(s));
    let mut said = Vec::new();
    for _ in 0..3 {
        let update = rt.a11y_update();
        said.extend(update.as_ref().map(announced).unwrap_or_default());
        rt.advance(1.0);
    }
    said
}

#[test]
fn a_live_region_in_another_is_told_once_by_itself() {
    assert_eq!(
        told_for(|s| s.status = Some("Saved")),
        [(Live::Polite, "Saved".to_string())]
    );
    assert_eq!(
        told_for(|s| s.own = Some("Lost")),
        [(Live::Assertive, "Lost".to_string())]
    );
}
