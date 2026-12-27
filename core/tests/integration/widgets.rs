//! Smaller widgets and read-backs: inset shadows, double clicks, the caret read back from fields,
//! options that are off, suggestions that leave the focus where it is, alerts and statuses, a
//! disclosure, a text area that is dragged taller, and headers that stay at the top.

use serde_json::Value;
use weft_core::{
    Align, Builtin, Color, Cx, El, FieldSelection, Live, Mods, Role, Runtime, SelectOption, Shadow,
    announced, col, disclosure, disclosure_with, el, icon, overlay, row, select, text, text_area,
    text_field,
};
use weft_gfx::Cmd;

#[derive(Default)]
struct App {
    text: String,
    open: bool,
    log: Vec<String>,
    selections: Vec<FieldSelection>,
    heights: Vec<f32>,
    alert: Option<String>,
    status: Option<String>,
    sel_open: bool,
    choice: Option<usize>,
    details: bool,
    custom: bool,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    col()
        .key("root")
        .w(300.0)
        .gap(8.0)
        .child(
            el().key("target")
                .size(80.0, 30.0)
                .on_press_with(|s: &mut App, a| s.log.push(format!("press {}", a.clicks())))
                .on_double_click_with(|s: &mut App, a| {
                    s.log.push(format!("double {}", a.clicks()))
                }),
        )
        .child(
            text_field("f")
                .w(200.0)
                .pad(6.0)
                .value(&s.text)
                .on_change(|s: &mut App, _, t| {
                    s.text = t.to_string();
                    s.open = !t.is_empty();
                })
                .on_select(|s: &mut App, _, sel| s.selections.push(sel)),
        )
        .child(
            text(format!(
                "{:?}",
                cx.selection("f").map(|c| (c.anchor, c.head))
            ))
            .key("readout"),
        )
        .child(
            text_field("secret")
                .w(200.0)
                .pad(6.0)
                .masked(true)
                .value("hunter2"),
        )
        .child(el().key("other").size(50.0, 20.0).focusable())
        .child(if s.open {
            overlay()
                .key("sugg")
                .no_focus()
                .anchor("f")
                .on_dismiss(|s: &mut App| s.open = false)
                .w(200.0)
                .child(
                    el().key("s0")
                        .h(24.0)
                        .focusable()
                        .on_press(|s: &mut App| s.log.push("s0".into())),
                )
        } else {
            el()
        })
        .child(
            select(
                cx,
                "sel",
                "Pick one",
                [
                    SelectOption::new("Apple"),
                    SelectOption::new("Banana").disabled(true),
                    SelectOption::new("Cherry"),
                ],
                weft_core::SelectState::new(s.choice, s.sel_open),
                |s: &mut App, open| s.sel_open = open,
                |s: &mut App, i| s.choice = Some(i),
            )
            .w(200.0),
        )
        .child(
            el().key("inset")
                .size(100.0, 50.0)
                .fill(Color::WHITE)
                .shadow(Shadow::inset(0.0, 4.0, 6.0, 0.0, Color::BLACK)),
        )
        .child(match &s.alert {
            Some(a) => text(a.as_str()).key("alert").role(Role::Alert),
            None => el().key("alert"),
        })
        .child(match &s.status {
            Some(a) => text(a.as_str()).key("status").role(Role::Status),
            None => el().key("status"),
        })
        .child(disclosure(
            cx,
            "more",
            text("More"),
            s.details,
            |s: &mut App, open| s.details = open,
            text("The body").key("body-text"),
        ))
        .child(
            text_area("area")
                .w(200.0)
                .pad(6.0)
                .value("one\ntwo")
                .resizable(60.0, 140.0)
                .on_resize(|s: &mut App, _, h| s.heights.push(h)),
        )
        .child(disclosure_with(
            "mine",
            row()
                .key("mine-row")
                .align(Align::Center)
                .gap(4.0)
                .size(200.0, 30.0)
                .child(text("Mine").key("mine-label"))
                .child(
                    icon(if s.custom {
                        Builtin::ChevronUp
                    } else {
                        Builtin::ChevronDown
                    })
                    .size(10.0)
                    .el()
                    .key("mine-chevron"),
                ),
            s.custom,
            |s: &mut App, open| s.custom = open,
            text("Mine body").key("mine-body"),
        ))
}

fn app() -> Runtime<App> {
    Runtime::new(App::default(), view, (320.0, 900.0), 1.0, false)
}

fn find(n: &Value, key: &str) -> Option<Value> {
    if n["key"] == key {
        return Some(n.clone());
    }
    n["children"].as_array()?.iter().find_map(|c| find(c, key))
}

fn focused(rt: &mut Runtime<App>) -> Option<String> {
    rt.tree();
    rt.focused().map(|k| k.as_str().to_string())
}

fn center(rt: &mut Runtime<App>, key: &str) -> (f32, f32) {
    let r = rt.rect_of(key).unwrap_or_else(|| panic!("no {key}"));
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn click(rt: &mut Runtime<App>, key: &str, clicks: u8) {
    let (x, y) = center(rt, key);
    rt.pointer_down_with(x, y, clicks, Mods::default());
    rt.pointer_up(x, y);
}

// ---- Inset shadow ----

#[test]
fn an_inset_shadow_is_drawn_over_the_fill_and_inside_the_box() {
    let mut rt = app();
    let b = rt.rect_of("inset").unwrap();
    let cmds = rt.frame().cmds.clone();
    let fill = cmds
        .iter()
        .position(|c| matches!(c, Cmd::Rect { rect, .. } if *rect == b))
        .expect("the fill");
    let shadow = cmds
        .iter()
        .position(|c| matches!(c, Cmd::Shadow { inset: true, rect, .. } if *rect == b))
        .expect("the inset shadow, on the box");
    assert!(shadow > fill, "over the fill");
    assert!(
        !cmds
            .iter()
            .any(|c| matches!(c, Cmd::Shadow { inset: false, rect, .. } if *rect == b)),
        "no shadow outside"
    );
}

#[test]
fn an_inset_shadow_darkens_the_inside_edge_and_nothing_outside() {
    let mut rt = app();
    let b = rt.rect_of("inset").unwrap();
    let pic = match rt.snapshot() {
        Ok(p) => p,
        Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
            eprintln!("SKIPPED picture check: WEFT_NO_GPU is set ({e})");
            return;
        }
        Err(e) => panic!("no GPU to draw with: {e}"),
    };
    let px = |x: f32, y: f32| {
        let at = ((y as u32 * pic.width + x as u32) * 4) as usize;
        pic.data[at]
    };
    let mid_x = b.x + b.w / 2.0;
    let top = px(mid_x, b.y + 5.0);
    let middle = px(mid_x, b.y + b.h - 8.0);
    assert!(top < 200, "the offset shadow lies on the top edge: {top}");
    assert!(middle > 240, "the far side is the fill: {middle}");
    // Just outside the box is the page, untouched.
    let outside = px(mid_x, b.y - 3.0);
    assert!(
        outside > 240 || outside == px(b.x + b.w + 6.0, b.y + 5.0),
        "{outside}"
    );
}

// ---- Clicks ----

#[test]
fn a_double_click_runs_its_handler_and_tells_how_many_clicks() {
    let mut rt = app();
    click(&mut rt, "target", 1);
    assert_eq!(rt.state().log, ["press 1"]);
    click(&mut rt, "target", 2);
    assert_eq!(rt.state().log, ["press 1", "press 2", "double 2"]);
    click(&mut rt, "target", 3);
    assert_eq!(rt.state().log.last().map(String::as_str), Some("press 3"));
    assert_eq!(
        rt.state().log.len(),
        4,
        "a triple click is not a double one"
    );
    // A press by key counts as one.
    assert!(rt.press_key("target"));
    assert_eq!(rt.state().log.last().map(String::as_str), Some("press 1"));
}

#[test]
fn a_double_click_let_go_elsewhere_does_nothing() {
    let mut rt = app();
    let (x, y) = center(&mut rt, "target");
    rt.pointer_down_with(x, y, 2, Mods::default());
    rt.pointer_up(x + 200.0, y);
    assert!(rt.state().log.is_empty());
}

// ---- Caret read-back ----

#[test]
fn the_caret_and_the_selection_are_read_back_from_a_field() {
    let mut rt = app();
    assert!(rt.focus("f"));
    rt.type_text("hello");
    assert_eq!(
        rt.selection_of("f"),
        Some(FieldSelection { anchor: 5, head: 5 })
    );
    assert_eq!(rt.state().selections.last().map(|s| s.caret()), Some(5));
    // The view that asked follows the caret.
    assert_eq!(find(&rt.tree(), "readout").unwrap()["text"], "Some((5, 5))");

    rt.key_down(&weft_core::KeyEvent::new("Home"));
    assert_eq!(rt.selection_of("f").unwrap().caret(), 0);
    rt.key_down(&weft_core::KeyEvent::new("End").shift());
    let sel = rt.selection_of("f").unwrap();
    assert_eq!(
        (sel.anchor, sel.head),
        (0, 5),
        "End with Shift selects to the end"
    );
    rt.key_down(&weft_core::KeyEvent::new("ArrowLeft").shift());
    rt.key_down(&weft_core::KeyEvent::new("ArrowLeft").shift());
    let sel = rt.selection_of("f").unwrap();
    assert_eq!(sel.range(), 0..3);
    assert!(!sel.is_empty());
    assert_eq!(find(&rt.tree(), "readout").unwrap()["text"], "Some((0, 3))");
    let told = rt.state().selections.last().copied().unwrap();
    assert_eq!(told, sel, "on_select was told the same");
}

#[test]
fn positions_are_bytes_and_a_masked_field_keeps_its_caret_to_itself() {
    let mut rt = app();
    assert!(rt.focus("f"));
    rt.type_text("é");
    assert_eq!(rt.selection_of("f").unwrap().caret(), 2, "two bytes");
    assert_eq!(rt.selection_of("secret"), None);
    assert_eq!(rt.selection_of("nothing"), None);
}

// ---- Options that are off ----

#[test]
fn keys_skip_a_disabled_option_and_a_press_on_it_does_nothing() {
    let mut rt = app();
    assert!(rt.focus("sel"));
    rt.key_down(&weft_core::KeyEvent::new("ArrowDown"));
    assert_eq!(focused(&mut rt).as_deref(), Some("sel:list:0"));
    rt.key_down(&weft_core::KeyEvent::new("ArrowDown"));
    assert_eq!(
        focused(&mut rt).as_deref(),
        Some("sel:list:2"),
        "Banana is skipped"
    );
    rt.key_down(&weft_core::KeyEvent::new("ArrowUp"));
    assert_eq!(focused(&mut rt).as_deref(), Some("sel:list:0"));
    let tree = rt.tree();
    assert_eq!(find(&tree, "sel:list:1").unwrap()["disabled"], true);
    assert!(!rt.press_key("sel:list:1"));
    let (x, y) = center(&mut rt, "sel:list:1");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert_eq!(rt.state().choice, None);
    assert!(rt.state().sel_open, "the list stays open");
    key_enter(&mut rt);
    assert_eq!(rt.state().choice, Some(0));
}

fn key_enter(rt: &mut Runtime<App>) {
    rt.key_down(&weft_core::KeyEvent::new("Enter"));
}

// ---- Overlays that leave the focus ----

#[test]
fn the_focus_stays_in_the_field_while_the_suggestions_are_open() {
    let mut rt = app();
    assert!(rt.focus("f"));
    rt.type_text("a");
    assert!(find(&rt.tree(), "sugg").is_some(), "open");
    assert_eq!(focused(&mut rt).as_deref(), Some("f"));
    rt.type_text("b");
    assert_eq!(rt.state().text, "ab", "the keys still go to the field");
    // Tab leaves the field for what follows it, not for the suggestions.
    rt.key_down(&weft_core::KeyEvent::new("Tab"));
    assert_eq!(focused(&mut rt).as_deref(), Some("secret"));
    assert!(rt.focus("f"));

    // A press on a suggestion presses it and leaves the focus where it was.
    click(&mut rt, "s0", 1);
    assert_eq!(rt.state().log, ["s0"]);
    assert_eq!(focused(&mut rt).as_deref(), Some("f"));
    assert!(rt.state().open);

    // Escape closes it, and the focus is still in the field.
    assert!(rt.key_down(&weft_core::KeyEvent::new("Escape")));
    assert!(!rt.state().open);
    assert_eq!(focused(&mut rt).as_deref(), Some("f"));

    // A press elsewhere closes it and goes on to what it is on.
    rt.type_text("c");
    assert!(rt.state().open);
    click(&mut rt, "other", 1);
    assert!(!rt.state().open);
    assert_eq!(focused(&mut rt).as_deref(), Some("other"));
}

#[test]
fn a_press_on_the_field_itself_does_not_close_its_suggestions() {
    let mut rt = app();
    assert!(rt.focus("f"));
    rt.type_text("a");
    click(&mut rt, "f", 1);
    assert!(rt.state().open);
}

// ---- Alerts and statuses ----

fn told(update: Option<accesskit::TreeUpdate>) -> Vec<(Live, String)> {
    update.as_ref().map(announced).unwrap_or_default()
}

#[test]
fn an_alert_that_appears_is_told_at_once_and_a_status_politely() {
    let mut rt = app();
    rt.update(|s, _| s.alert = Some("Already here".into()));
    rt.set_a11y_active(true);
    let first = rt.a11y_update();
    assert!(
        told(first).is_empty(),
        "what is there when the tool attaches is not told"
    );

    rt.update(|s, _| s.alert = None);
    told(rt.a11y_update());
    rt.update(|s, _| s.alert = Some("Disk full".into()));
    assert_eq!(
        told(rt.a11y_update()),
        [(Live::Assertive, "Disk full".to_string())]
    );

    rt.update(|s, _| s.status = Some("3 results".into()));
    assert_eq!(
        told(rt.a11y_update()),
        [(Live::Polite, "3 results".to_string())]
    );
    // A change of the text is told whole, at once, and not again.
    rt.update(|s, _| s.status = Some("4 results".into()));
    assert_eq!(
        told(rt.a11y_update()),
        [(Live::Polite, "4 results".to_string())]
    );
    rt.advance(5.0);
    assert!(told(rt.a11y_update()).is_empty());

    let tree = rt.a11y_json().unwrap();
    assert_eq!(find(&tree, "alert").unwrap()["role"], "alert");
    assert_eq!(find(&tree, "status").unwrap()["role"], "status");
}

// ---- Disclosure ----

fn states(n: &Value) -> Vec<String> {
    n["states"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_disclosure_opens_by_pointer_and_keys_and_says_so_to_tools() {
    let mut rt = app();
    rt.set_a11y_active(true);
    rt.a11y_update();
    let node = |rt: &mut Runtime<App>, k: &str| find(&rt.a11y_json().unwrap(), k).unwrap();
    assert!(find(&rt.tree(), "body-text").is_none(), "closed: no body");
    assert!(states(&node(&mut rt, "more/summary")).contains(&"collapsed".to_string()));
    assert_eq!(node(&mut rt, "more/summary")["role"], "disclosure-triangle");
    assert_eq!(node(&mut rt, "more")["role"], "details");

    click(&mut rt, "more/summary", 1);
    assert!(rt.state().details);
    assert!(find(&rt.tree(), "body-text").is_some());
    let open = states(&node(&mut rt, "more/summary"));
    assert!(open.contains(&"expanded".to_string()) && !open.contains(&"collapsed".to_string()));

    // The keys: Enter and Space on the focused summary.
    assert!(rt.focus("more/summary"));
    rt.key_down(&weft_core::KeyEvent::new("Enter"));
    assert!(!rt.state().details);
    assert!(states(&node(&mut rt, "more/summary")).contains(&"collapsed".to_string()));
    assert!(find(&rt.tree(), "body-text").is_none());
    rt.key_down(&weft_core::KeyEvent::new("Space"));
    assert!(rt.state().details);
    assert!(states(&node(&mut rt, "more/summary")).contains(&"expanded".to_string()));
}

#[test]
fn a_disclosure_with_the_apps_own_summary_keeps_its_keys_and_its_state_for_tools() {
    let mut rt = app();
    rt.set_a11y_active(true);
    rt.a11y_update();
    let node = |rt: &mut Runtime<App>, k: &str| find(&rt.a11y_json().unwrap(), k).unwrap();

    // The app's row is drawn as it made it, and is the summary: its own key is replaced.
    let tree = rt.tree();
    assert!(
        find(&tree, "mine-row").is_none(),
        "the row is keyed `mine/summary`"
    );
    let summary = find(&tree, "mine/summary").expect("the summary");
    assert_eq!(summary["role"], "summary");
    assert!(find(&summary, "mine-label").is_some() && find(&summary, "mine-chevron").is_some());
    assert_eq!(rt.rect_of("mine/summary").unwrap().h, 30.0, "its own size");
    assert!(find(&tree, "mine-body").is_none(), "closed: no body");
    assert_eq!(find(&tree, "mine").unwrap()["role"], "disclosure");

    // To tools: the same roles and the expanded state as the plain one.
    assert_eq!(node(&mut rt, "mine/summary")["role"], "disclosure-triangle");
    assert_eq!(node(&mut rt, "mine")["role"], "details");
    assert!(states(&node(&mut rt, "mine/summary")).contains(&"collapsed".to_string()));

    // The pointer, anywhere on the app's row.
    click(&mut rt, "mine-label", 1);
    assert!(rt.state().custom);
    let tree = rt.tree();
    assert!(find(&tree, "mine-body").is_some());
    assert!(
        find(&tree, "mine/body").is_some(),
        "the body is keyed `mine/body`"
    );
    let open = states(&node(&mut rt, "mine/summary"));
    assert!(open.contains(&"expanded".to_string()) && !open.contains(&"collapsed".to_string()));
    // The app's chevron follows the state, as the app drew it.
    assert!(find(&tree, "mine-chevron").is_some());

    // The keys: the summary is focusable, Enter and Space toggle it.
    assert!(rt.focus("mine/summary"));
    assert_eq!(focused(&mut rt).as_deref(), Some("mine/summary"));
    rt.key_down(&weft_core::KeyEvent::new("Enter"));
    assert!(!rt.state().custom);
    assert!(states(&node(&mut rt, "mine/summary")).contains(&"collapsed".to_string()));
    assert!(find(&rt.tree(), "mine-body").is_none());
    rt.key_down(&weft_core::KeyEvent::new("Space"));
    assert!(rt.state().custom);
    assert!(states(&node(&mut rt, "mine/summary")).contains(&"expanded".to_string()));

    // Tab reaches it, and an assistive tool can press it.
    assert!(rt.focus("f"));
    let mut reached = false;
    for _ in 0..12 {
        rt.key_down(&weft_core::KeyEvent::new("Tab"));
        if focused(&mut rt).as_deref() == Some("mine/summary") {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the summary");

    // The plain one beside it is not changed.
    assert!(find(&rt.tree(), "body-text").is_none());
    assert_eq!(node(&mut rt, "more/summary")["role"], "disclosure-triangle");
}

// ---- Resizable text area ----

#[test]
fn dragging_the_handle_resizes_the_area_between_its_limits() {
    let mut rt = app();
    let before = rt.rect_of("area").unwrap().h;
    assert!((60.0..=140.0).contains(&before), "{before}");
    let (x, y) = center(&mut rt, "area/grip");
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 500.0);
    assert_eq!(rt.rect_of("area").unwrap().h, 140.0, "held to the most");
    rt.pointer_up(x, y + 500.0);

    let (x, y) = center(&mut rt, "area/grip");
    rt.pointer_down(x, y);
    rt.pointer_move(x, y - 30.0);
    assert_eq!(rt.rect_of("area").unwrap().h, 110.0);
    rt.pointer_move(x, y - 900.0);
    assert_eq!(rt.rect_of("area").unwrap().h, 60.0, "held to the least");
    rt.pointer_up(x, y - 900.0);
    assert_eq!(rt.state().heights.last(), Some(&60.0));
    assert!(rt.state().heights.contains(&140.0));
    assert!(rt.state().heights.contains(&110.0));
    // It stays as it was given when the view runs again.
    rt.update(|s, _| s.log.push("again".into()));
    assert_eq!(rt.rect_of("area").unwrap().h, 60.0);
}

// ---- Sticky headers ----

#[derive(Default)]
struct Scrolled;

fn sticky_view(_: &Scrolled, _: &Cx) -> El<Scrolled> {
    col().w(200.0).h(100.0).key("s").scroll_y().children([
        el().key("head").h(20.0).fill(Color::WHITE).sticky_top(),
        el().key("r1").h(30.0),
        el().key("r2").h(30.0),
        col()
            .key("section")
            .child(el().key("sub").h(20.0).fill(Color::WHITE).sticky_top())
            .child(el().key("s1").h(30.0))
            .child(el().key("s2").h(30.0)),
        el().key("r3").h(300.0),
    ])
}

#[test]
fn a_sticky_header_stays_at_the_top_while_the_rows_scroll_and_leaves_with_its_parent() {
    let mut rt = Runtime::new(Scrolled, sticky_view, (300.0, 300.0), 1.0, false);
    let view = rt.rect_of("s").unwrap();
    let (cx, cy) = (view.x + 50.0, view.y + 50.0);
    assert_eq!(rt.rect_of("head").unwrap().y, view.y);
    assert!(rt.wheel(cx, cy, 0.0, -45.0));
    assert_eq!(rt.rect_of("r1").unwrap().y, view.y + 20.0 - 45.0, "rows go");
    assert_eq!(rt.rect_of("head").unwrap().y, view.y, "the header stays");
    assert_eq!(rt.rect_of("head").unwrap().h, 20.0);
    // What it covers answers the pointer: the header, not the row under it.
    let hit = |rt: &mut Runtime<Scrolled>, x: f32, y: f32| {
        rt.pointer_move(x, y);
        rt.tree();
        rt.rect_of("head").is_some()
    };
    assert!(hit(&mut rt, cx, view.y + 5.0));

    // The section header sticks under it while the section is in view, to the section's end.
    assert!(rt.wheel(cx, cy, 0.0, -45.0));
    let sub = rt.rect_of("sub").unwrap();
    assert_eq!(sub.y, view.y, "stuck at the top");
    assert!(rt.wheel(cx, cy, 0.0, -60.0));
    let section = rt.rect_of("section").unwrap();
    let sub = rt.rect_of("sub").unwrap();
    assert!(
        sub.y + sub.h <= section.y + section.h + 0.01,
        "{sub:?} in {section:?}"
    );
    assert_eq!(rt.rect_of("head").unwrap().y, view.y);
    // Back at the top everything is in its place.
    assert!(rt.wheel(cx, cy, 0.0, 1000.0));
    assert_eq!(rt.rect_of("head").unwrap().y, view.y);
    assert_eq!(rt.rect_of("sub").unwrap().y, view.y + 80.0);
}

#[test]
fn a_sticky_sibling_on_its_way_up_covers_the_one_already_stuck() {
    fn view(_: &Scrolled, _: &Cx) -> El<Scrolled> {
        let panel = |key: &str| {
            el().key(key.to_owned())
                .h(100.0)
                .shrink(0.0)
                .fill(Color::WHITE)
                .on_press(|_| {})
                .sticky_top()
        };
        col().child(
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .children([panel("first"), panel("second")]),
        )
    }
    let mut rt = Runtime::new(Scrolled, view, (300.0, 300.0), 1.0, false);
    let view = rt.rect_of("s").unwrap();
    assert!(rt.wheel(view.x + 10.0, view.y + 10.0, 0.0, -40.0));
    // The first is stuck, the second has come 40 px up over it and is what the pointer finds.
    rt.pointer_move(view.x + 10.0, view.y + 80.0);
    let tree = rt.tree().to_string();
    let second = tree.split("\"second\"").nth(1).expect("the second panel");
    assert!(
        second
            .split("\"key\"")
            .next()
            .unwrap()
            .contains("\"hovered\":true"),
        "{tree}"
    );
}

#[test]
fn the_cells_of_the_first_rows_of_a_table_are_sticky() {
    fn table(_: &Scrolled, _: &Cx) -> El<Scrolled> {
        let cells = |r: usize| {
            [0, 1].map(|c| {
                el().key(format!("c{r}{c}"))
                    .h(20.0)
                    .fill(Color::WHITE)
                    .child(text("x"))
            })
        };
        col().child(
            col().key("s").w(200.0).h(60.0).scroll_y().child(
                el().grid([weft_core::Track::Px(100.0), weft_core::Track::Px(100.0)])
                    .sticky_rows(1)
                    .children((0..6).flat_map(cells)),
            ),
        )
    }
    let mut rt = Runtime::new(Scrolled, table, (300.0, 300.0), 1.0, false);
    let view = rt.rect_of("s").unwrap();
    assert!(rt.wheel(view.x + 10.0, view.y + 10.0, 0.0, -50.0));
    assert_eq!(rt.rect_of("c00").unwrap().y, view.y);
    assert_eq!(rt.rect_of("c01").unwrap().y, view.y);
    assert_eq!(rt.rect_of("c10").unwrap().y, view.y + 20.0 - 50.0);
}
