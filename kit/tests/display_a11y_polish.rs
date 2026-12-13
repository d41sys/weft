//! Accessibility & arithmetic safety regression tests for Wave 15C (#294):
//! `Breadcrumb`, `Tag::workflow`, `User`, `Timeline`, and `Note` diffstat (`kit/src/notes.rs`).

#![forbid(unsafe_code)]

use accesskit::{AriaCurrent, Live as AkLive, Node, Role as AkRole};
use serde_json::Value;
use weft::{Builtin, Cx, El, Runtime, col};
use weft_kit::{
    Breadcrumb, Note, NoteStepStatus, Presence, StepItem, StepState, Steps, Tag, TagSize, Timeline,
    TimelineItem, Tone, User, UserSize, WorkflowState,
};

fn visible_images(nodes: &[(accesskit::NodeId, Node)]) -> Vec<&Node> {
    nodes
        .iter()
        .map(|(_, n)| n)
        .filter(|n| n.role() == AkRole::Image && !n.is_hidden())
        .collect()
}

fn find_json_key<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find_json_key(c, key))
}

fn collect_visible_texts(node: &Value, out: &mut Vec<String>) {
    let hidden = node["states"]
        .as_array()
        .is_some_and(|s| s.iter().any(|v| v == "hidden"));
    if hidden {
        return;
    }
    if node["role"] == "label"
        && let Some(val) = node["name"].as_str()
    {
        out.push(val.to_string());
    }
    if let Some(children) = node["children"].as_array() {
        for c in children {
            collect_visible_texts(c, out);
        }
    }
}

#[test]
fn breadcrumb_hides_decorative_chevron_separators_from_accesskit() {
    struct State {
        path: Vec<&'static str>,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        col().w(600.0).child(
            Breadcrumb::new("crumbs", "You are here", s.path.clone())
                .on_select(|st: &mut State, _, i| st.path.truncate(i + 1))
                .build(cx),
        )
    }

    let mut rt = Runtime::new(
        State {
            path: vec!["Home", "Projects", "Weft"],
        },
        view,
        (600.0, 200.0),
        1.0,
        false,
    );
    rt.frame();

    let update = rt.a11y_tree_update();
    assert!(
        visible_images(&update.nodes).is_empty(),
        "breadcrumb chevron separators must be a11y_hidden (no visible AkRole::Image nodes)"
    );

    let tree = rt.a11y_json().expect("a11y tree");
    let nav = find_json_key(&tree, "crumbs").expect("breadcrumb navigation node");
    assert_eq!(nav["role"], "navigation");
    assert_eq!(nav["name"], "You are here");

    let home = find_json_key(&tree, "crumbs:0").expect("first crumb");
    assert_eq!(home["role"], "link");
    assert_eq!(home["name"], "Home");
    assert!(home.get("current").is_none());

    let current = find_json_key(&tree, "crumbs:2").expect("current crumb");
    assert!(
        current["states"]
            .as_array()
            .is_some_and(|s| s.iter().any(|v| v == "current")),
        "last crumb must retain aria-current"
    );
    assert_eq!(
        current["current"], "location",
        "last crumb must expose Current::Location"
    );
    let current_id = current["id"].as_u64().expect("current crumb node id");
    let current_ak = update
        .nodes
        .iter()
        .find(|(id, _)| id.0 == current_id)
        .map(|(_, n)| n)
        .expect("current crumb in AccessKit tree");
    assert_eq!(current_ak.aria_current(), Some(AriaCurrent::Location));

    assert!(rt.press_key("crumbs:1"));
    assert_eq!(rt.state().path, ["Home", "Projects"]);
}

#[test]
fn steps_exposes_current_step_for_interactive_and_static_steppers() {
    struct State {
        active: usize,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        let wizard_items = ["Account", "Team", "Plan"]
            .into_iter()
            .enumerate()
            .map(|(i, title)| {
                let st = if i < s.active {
                    StepState::Done
                } else if i == s.active {
                    StepState::Current
                } else {
                    StepState::Upcoming
                };
                StepItem::new(title, st)
            });
        col()
            .w(600.0)
            .gap(16.0)
            .child(
                Steps::new("wiz", wizard_items)
                    .on_select(|st: &mut State, _, i| st.active = i)
                    .build(cx),
            )
            .child(
                Steps::new(
                    "deploy",
                    [
                        StepItem::new("Build", StepState::Done),
                        StepItem::new("Test", StepState::Done),
                        StepItem::new("Deploy", StepState::Current),
                    ],
                )
                .build(cx),
            )
    }

    let mut rt = Runtime::new(State { active: 1 }, view, (600.0, 240.0), 1.0, false);
    rt.frame();

    let update = rt.a11y_tree_update();
    let ak_by_id: std::collections::HashMap<u64, &Node> =
        update.nodes.iter().map(|(id, n)| (id.0, n)).collect();
    let tree = rt.a11y_json().expect("a11y tree");

    for (key, is_current) in [("wiz:st0", false), ("wiz:st1", true), ("wiz:st2", false)] {
        let item = find_json_key(&tree, key).unwrap_or_else(|| panic!("missing step `{key}`"));
        let has_current = item["states"]
            .as_array()
            .is_some_and(|s| s.iter().any(|v| v == "current"));
        let id = item["id"].as_u64().expect("step node id");
        if is_current {
            assert!(has_current, "{key} must include `current` in states");
            assert_eq!(
                item["current"], "step",
                "{key} must expose `current = step`"
            );
            assert_eq!(
                ak_by_id[&id].aria_current(),
                Some(AriaCurrent::Step),
                "{key}"
            );
        } else {
            assert!(!has_current, "{key} must not include `current` in states");
            assert!(item.get("current").is_none(), "{key} must omit `current`");
            assert_eq!(ak_by_id[&id].aria_current(), None, "{key}");
        }
    }

    // Static stepper (`deploy`): only the active `Deploy` step node carries `Current::Step`.
    let deploy = find_json_key(&tree, "deploy").expect("static deploy stepper");
    let deploy_kids = deploy["children"]
        .as_array()
        .expect("static deploy stepper children");
    let current_static: Vec<&Value> = deploy_kids
        .iter()
        .filter(|child| {
            child["states"]
                .as_array()
                .is_some_and(|s| s.iter().any(|v| v == "current"))
        })
        .collect();
    assert_eq!(
        current_static.len(),
        1,
        "exactly one static step node must carry `current` state"
    );
    assert_eq!(current_static[0]["current"], "step");
    let static_id = current_static[0]["id"].as_u64().expect("static step id");
    assert_eq!(ak_by_id[&static_id].aria_current(), Some(AriaCurrent::Step));
    let mut static_texts = Vec::new();
    collect_visible_texts(current_static[0], &mut static_texts);
    assert!(
        static_texts.iter().any(|t| t == "Deploy"),
        "current static step node must wrap the active step title, got {static_texts:?}"
    );
    for child in deploy_kids {
        let id = child["id"].as_u64().expect("child id");
        if id != static_id {
            assert!(child.get("current").is_none());
            assert_eq!(ak_by_id[&id].aria_current(), None);
        }
    }

    // Selecting another step moves Current::Step to the newly active step.
    assert!(rt.press_key("wiz:st2"));
    rt.frame();
    let update = rt.a11y_tree_update();
    let ak_by_id: std::collections::HashMap<u64, &Node> =
        update.nodes.iter().map(|(id, n)| (id.0, n)).collect();
    let tree = rt.a11y_json().expect("a11y tree");

    let prev = find_json_key(&tree, "wiz:st1").expect("previous step");
    assert!(prev.get("current").is_none());
    assert_eq!(ak_by_id[&prev["id"].as_u64().unwrap()].aria_current(), None);

    let next = find_json_key(&tree, "wiz:st2").expect("new current step");
    assert_eq!(next["current"], "step");
    assert_eq!(
        ak_by_id[&next["id"].as_u64().unwrap()].aria_current(),
        Some(AriaCurrent::Step)
    );
}

#[test]
fn workflow_badge_uses_live_off_and_hides_decorative_icon() {
    struct State {
        mounted: bool,
        custom_label: &'static str,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        let mut root = col().w(600.0).gap(6.0);
        if s.mounted {
            root = root
                .child(Tag::workflow(WorkflowState::Open).key("st-open").build(cx))
                .child(
                    Tag::workflow(WorkflowState::InProgress)
                        .key("st-prog")
                        .build(cx),
                )
                .child(
                    Tag::workflow(WorkflowState::Merged)
                        .key("st-merged")
                        .build(cx),
                )
                .child(
                    Tag::workflow(WorkflowState::Closed)
                        .key("st-closed")
                        .build(cx),
                )
                .child(
                    Tag::workflow(WorkflowState::Draft)
                        .key("st-draft")
                        .build(cx),
                )
                .child(
                    Tag::workflow(WorkflowState::Blocked)
                        .key("st-blocked")
                        .label(s.custom_label)
                        .size(TagSize::Small)
                        .build(cx),
                );
        }
        root
    }

    let mut rt = Runtime::new(
        State {
            mounted: false,
            custom_label: "Blocked",
        },
        view,
        (600.0, 300.0),
        1.0,
        false,
    );
    rt.frame();

    // Attach assistive tool before mounting static workflow Tag pills.
    let _ = rt.a11y_tree_update();
    assert_eq!(rt.stats().a11y_announced, 0);

    // Mount all workflow Tag variants while a11y is active: Live::Off must prevent polite announcements.
    rt.update(|s, _| s.mounted = true);
    rt.advance(0.0);
    let _ = rt.a11y_update();
    assert_eq!(
        rt.stats().a11y_announced,
        0,
        "mounting static workflow Tag pills must not trigger live announcements"
    );

    let full = rt.a11y_tree_update();
    assert!(
        visible_images(&full.nodes).is_empty(),
        "workflow Tag decorative leading icons must be a11y_hidden"
    );
    assert!(
        full.nodes
            .iter()
            .all(|(_, n)| !matches!(n.live(), Some(AkLive::Polite | AkLive::Assertive))),
        "workflow Tag must not emit polite or assertive live nodes"
    );

    // Updating text on a Live::Off pill must also stay silent.
    rt.update(|s, _| s.custom_label = "Waiting on CI");
    rt.advance(1.0);
    let _ = rt.a11y_update();
    assert_eq!(rt.stats().a11y_announced, 0);
    assert!(rt.a11y_delay().is_none());

    let tree = rt.a11y_json().expect("a11y tree");
    let open = find_json_key(&tree, "st-open").expect("open workflow badge");
    assert_eq!(open["role"], "status");
    assert_eq!(open["name"], "Open");
    let blocked = find_json_key(&tree, "st-blocked").expect("blocked workflow badge");
    assert_eq!(blocked["role"], "status");
    assert_eq!(blocked["name"], "Waiting on CI");
}

#[test]
fn persona_hides_decorative_initials_coin_from_accesskit() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col()
            .w(400.0)
            .gap(8.0)
            .child(
                User::new("Ada Lovelace")
                    .key("p-ada")
                    .secondary("Graphics Lead")
                    .presence(Presence::Available)
                    .size(UserSize::Medium)
                    .tone(Tone::Accent)
                    .build(cx),
            )
            .child(
                User::new("Ken Thompson")
                    .key("p-ken")
                    .size(UserSize::Small)
                    .build(cx),
            )
    }

    let mut rt = Runtime::new((), view, (400.0, 200.0), 1.0, false);
    rt.frame();

    let update = rt.a11y_tree_update();
    for (_, n) in &update.nodes {
        assert_ne!(
            n.value(),
            Some("AL"),
            "decorative initials 'AL' must not be exposed in AccessKit"
        );
        assert_ne!(
            n.label(),
            Some("AL"),
            "decorative initials 'AL' must not be exposed as a label in AccessKit"
        );
        assert_ne!(
            n.value(),
            Some("KT"),
            "decorative initials 'KT' must not be exposed in AccessKit"
        );
    }

    let tree = rt.a11y_json().expect("a11y tree");
    let ada = find_json_key(&tree, "p-ada").expect("Ada persona group");
    assert_eq!(ada["role"], "group");
    assert_eq!(ada["name"], "Ada Lovelace, Available");

    let mut visible = Vec::new();
    collect_visible_texts(ada, &mut visible);
    assert_eq!(visible, vec!["Ada Lovelace", "Graphics Lead"]);

    let ken = find_json_key(&tree, "p-ken").expect("Ken persona group");
    assert_eq!(ken["role"], "group");
    assert_eq!(ken["name"], "Ken Thompson");
}

#[test]
fn timeline_hides_marker_icons_from_accesskit() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col().w(480.0).child(
            Timeline::new([
                TimelineItem::new("Build succeeded")
                    .detail("All 5 checks passed")
                    .time("just now")
                    .tone(Tone::Success)
                    .icon(Builtin::CircleCheck),
                TimelineItem::new("Deployed to staging")
                    .detail("Artifact verified")
                    .time("5m ago")
                    .tone(Tone::Accent)
                    .icon(Builtin::Zap),
                TimelineItem::new("PR opened")
                    .time("1h ago")
                    .tone(Tone::Neutral),
            ])
            .key("tl")
            .build(cx),
        )
    }

    let mut rt = Runtime::new((), view, (480.0, 300.0), 1.0, false);
    rt.frame();

    let update = rt.a11y_tree_update();
    assert!(
        visible_images(&update.nodes).is_empty(),
        "Timeline marker icons must be a11y_hidden (no visible AkRole::Image nodes)"
    );

    let list_items = update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == AkRole::ListItem)
        .count();
    assert_eq!(list_items, 3, "Timeline must expose all 3 ListItem nodes");

    let tree = rt.a11y_json().expect("a11y tree");
    let tl = find_json_key(&tree, "tl").expect("timeline list node");
    assert_eq!(tl["role"], "list");

    let mut visible = Vec::new();
    collect_visible_texts(tl, &mut visible);
    assert!(visible.iter().any(|t| t == "Build succeeded"));
    assert!(visible.iter().any(|t| t == "Deployed to staging"));
    assert!(visible.iter().any(|t| t == "PR opened"));
}

#[test]
fn note_diffstat_handles_u32_max_without_overflow_panic() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col().w(500.0).child(
            Note::new("diff-note")
                .size("u32 max both", u32::MAX, u32::MAX)
                .size("zero diff", 0, 0)
                .size("normal diff", 420, 12)
                .build(cx),
        )
    }

    let mut rt = Runtime::new((), view, (500.0, 300.0), 1.0, false);
    rt.frame();
    rt.advance(0.0);

    let bounds = rt.rect_of("diff-note").expect("diff-note layout rect");
    assert!(bounds.w.is_finite() && bounds.w > 0.0);
    assert!(bounds.h.is_finite() && bounds.h > 0.0);

    let _ = rt.a11y_tree_update();
    let tree = rt.a11y_json().expect("a11y tree");
    let note = find_json_key(&tree, "diff-note").expect("diff-note a11y node");
    let mut visible = Vec::new();
    collect_visible_texts(note, &mut visible);
    assert!(visible.iter().any(|t| t == "+4294967295"));
    assert!(visible.iter().any(|t| t == "-4294967295"));
    assert!(visible.iter().any(|t| t == "+0"));
    assert!(visible.iter().any(|t| t == "-0"));
}

#[test]
fn all_five_display_widgets_settle_to_zero_hz_idle() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col()
            .w(600.0)
            .gap(12.0)
            .child(Breadcrumb::new("b", "Path", ["Root", "Kit", "Display"]).build(cx))
            .child(Tag::workflow(WorkflowState::Open).key("s").build(cx))
            .child(
                User::new("Grace Hopper")
                    .key("p")
                    .secondary("Compiler Architect")
                    .presence(Presence::Available)
                    .build(cx),
            )
            .child(
                Timeline::new([
                    TimelineItem::new("Compiled")
                        .icon(Builtin::CircleCheck)
                        .tone(Tone::Success),
                    TimelineItem::new("Tested").time("1m ago"),
                ])
                .key("t")
                .build(cx),
            )
            .child(
                Note::new("n")
                    .facts([("Idle", "0 Hz")])
                    .steps([(NoteStepStatus::Done, "Settled", None)])
                    .size("kit/src", 10, 4)
                    .build(cx),
            )
    }

    let mut rt = Runtime::new((), view, (600.0, 600.0), 1.0, false);
    rt.frame();
    for _ in 0..10 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    let _ = rt.a11y_tree_update();

    assert!(!rt.is_animating(), "display widgets must settle to 0 Hz");
    assert!(!rt.is_moving(), "display widgets must not keep moving");
    assert!(
        !rt.is_dirty(),
        "settled display widgets must not stay dirty"
    );
    assert!(
        rt.a11y_delay().is_none(),
        "settled display widgets must not schedule a11y timers"
    );
}
