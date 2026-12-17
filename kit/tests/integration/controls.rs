//! The form controls: keys, what a tool is told, and where things are.

use crate::common;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::{alt, focused, has, key, list, node, rect};
use serde_json::Value;
use weft::{Cx, El, KeyEvent, Runtime, col, text_field};
use weft_kit::{
    Check, Checkbox, Choice, ComboEvent, ComboModel, Combobox, Field, NumberInput, NumberModel,
    RadioGroup, RotationRuler, Segmented, Slider, SliderModel, Switch,
};

struct Ui {
    check: Check,
    plan: Option<usize>,
    seg: Option<usize>,
    on: bool,
    volume: SliderModel,
    qty: NumberModel,
    combo: ComboModel,
    error: Option<&'static str>,
    changes: u32,
}

impl Ui {
    fn new() -> Ui {
        Ui {
            check: Check::Mixed,
            plan: Some(0),
            seg: Some(0),
            on: false,
            volume: SliderModel::new(50.0),
            qty: NumberModel::new(2.0),
            combo: ComboModel::new(""),
            error: None,
            changes: 0,
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .key("root")
        .w(400.0)
        .gap(12.0)
        .child(
            Checkbox::new("c", "Subscribe")
                .state(s.check)
                .on_change(|s: &mut Ui, _, to| {
                    s.check = to;
                    s.changes += 1;
                })
                .build(cx),
        )
        .child(
            Checkbox::new("cd", "Locked")
                .state(Check::On)
                .disabled(true)
                .on_change(|s: &mut Ui, _, _| s.changes += 100)
                .build(cx),
        )
        .child(
            Checkbox::new("ch", "Mute")
                .hide_label()
                .on_change(|_: &mut Ui, _, _| {})
                .build(cx),
        )
        .child(
            RadioGroup::new(
                "r",
                "Plan",
                [
                    Choice::new("A"),
                    Choice::new("B").disabled(true),
                    Choice::new("C"),
                ],
            )
            .selected(s.plan)
            .on_select(|s: &mut Ui, _, i| s.plan = Some(i))
            .build(cx),
        )
        .child(
            Segmented::new("sg", "Layout", ["List", "Grid", "Board"])
                .selected(s.seg)
                .on_select(|s: &mut Ui, _, i| s.seg = Some(i))
                .build(cx),
        )
        .child(
            Switch::new("sw", "Notify")
                .on(s.on)
                .on_change(|s: &mut Ui, _, on| s.on = on)
                .build(cx),
        )
        .child(
            Slider::new("sl", "Volume")
                .range(0.0, 100.0)
                .step(5.0)
                .bind(&s.volume, |s: &mut Ui| &mut s.volume)
                .build(cx),
        )
        .child(
            NumberInput::new("st", "Quantity")
                .steppers("Fewer", "More")
                .range(0.0, 10.0)
                .decimals(1)
                .bind(&s.qty, |s: &mut Ui| &mut s.qty)
                .build(cx),
        )
        .child(
            Field::new(
                "ff",
                "Email",
                text_field("em")
                    .w(200.0)
                    .pad(6.0)
                    .placeholder("name@example.org"),
            )
            .help("We never share it.")
            .error(s.error)
            .required(true)
            .build(cx),
        )
        .child(
            Combobox::new(
                "cb",
                "Fruit",
                ["Apple", "Apricot", "Banana", "Cherry"],
                "Nothing matches",
            )
            .bind(&s.combo, |s: &mut Ui| &mut s.combo)
            .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (400.0, 900.0), 1.0, false);
    rt.advance(0.0);
    rt
}

// ---- Checkbox ----

#[test]
fn space_turns_a_mixed_box_on_and_then_off() {
    let mut rt = runtime();
    assert!(has(&node(&mut rt, "c"), "mixed"));
    assert!(rt.focus("c"));
    key(&mut rt, "Space");
    assert_eq!(rt.state().check, Check::On);
    let n = node(&mut rt, "c");
    assert!(has(&n, "checked") && !has(&n, "mixed"));
    key(&mut rt, "Space");
    assert_eq!(rt.state().check, Check::Off);
}

#[test]
fn a_disabled_box_takes_no_press_and_no_focus() {
    let mut rt = runtime();
    assert!(!rt.press_key("cd"));
    assert!(!rt.focus("cd"));
    assert_eq!(rt.state().changes, 0);
    assert!(has(&node(&mut rt, "cd"), "disabled"));
}

#[test]
fn a_box_with_its_words_hidden_is_still_named_for_tools() {
    let mut rt = runtime();
    let n = node(&mut rt, "ch");
    assert_eq!(n["name"], "Mute");
    assert_eq!(rect(&mut rt, "ch").w, 16.0);
    assert!(rect(&mut rt, "c").w > 16.0);
}

// ---- Radio group and segmented control ----

#[test]
fn arrows_in_a_radio_group_skip_the_disabled_choice_and_join_the_ends() {
    let mut rt = runtime();
    assert!(rt.focus("r:0"));
    key(&mut rt, "ArrowDown");
    assert_eq!((rt.state().plan, focused(&rt).as_str()), (Some(2), "r:2"));
    key(&mut rt, "ArrowDown");
    assert_eq!(rt.state().plan, Some(0));
    key(&mut rt, "End");
    assert_eq!(rt.state().plan, Some(2));
    key(&mut rt, "Home");
    assert_eq!(rt.state().plan, Some(0));
    assert!(!rt.press_key("r:1"));
    assert_eq!(rt.state().plan, Some(0));
}

#[test]
fn a_radio_group_walks_from_the_focus_not_from_the_choice_that_is_taken() {
    let mut rt = runtime();
    // Tab came to the last choice, which is not the one taken.
    assert!(rt.focus("r:2"));
    key(&mut rt, "ArrowUp");
    assert_eq!(rt.state().plan, Some(0), "B is disabled, so up from C is A");
    let n = node(&mut rt, "r");
    assert_eq!(n["role"], "radio-group");
    assert!(has(&node(&mut rt, "r:0"), "checked"));
}

#[test]
fn a_segmented_control_takes_the_segment_the_arrow_reaches_and_has_the_focus_there() {
    let mut rt = runtime();
    assert!(rt.focus("sg:0"));
    key(&mut rt, "ArrowRight");
    assert_eq!((rt.state().seg, focused(&rt).as_str()), (Some(1), "sg:1"));
    key(&mut rt, "End");
    assert_eq!(rt.state().seg, Some(2));
    // The segments are side by side and as wide as their words.
    let (a, b) = (rect(&mut rt, "sg:0"), rect(&mut rt, "sg:1"));
    assert!(a.x + a.w <= b.x + 0.5 && a.w > 0.0);
}

// ---- Switch ----

#[test]
fn the_knob_of_a_switch_moves_to_the_other_end_and_at_once_when_motion_is_reduced() {
    let mut rt = runtime();
    let track = rect(&mut rt, "sw");
    let off = rect(&mut rt, "sw:knob");
    assert!(off.x < track.x + 6.0);
    rt.set_reduced_motion(true);
    assert!(rt.press_key("sw"));
    let on = rect(&mut rt, "sw:knob");
    assert!(on.x > off.x + 10.0, "the knob jumped: {off:?} -> {on:?}");
    assert!(on.x + on.w <= track.x + 36.0 + 0.5, "inside the track");
    assert!(has(&node(&mut rt, "sw"), "checked"));
}

// ---- Slider ----

#[test]
fn the_thumb_sits_in_the_track_at_the_ends_and_in_between() {
    let mut rt = runtime();
    let root = rect(&mut rt, "root");
    let fill = rect(&mut rt, "sl:fill");
    let thumb = rect(&mut rt, "sl");
    // 50 of 100: the thumb's middle is half way between its two end places.
    let room = root.w - thumb.w;
    assert!((thumb.x - (root.x + room / 2.0)).abs() < 1.0, "{thumb:?}");
    assert!((fill.w - room / 2.0).abs() < 1.0);
    rt.focus("sl");
    key(&mut rt, "End");
    rt.advance(0.06);
    let mid = rect(&mut rt, "sl");
    assert!(
        mid.x > thumb.x && mid.x + mid.w < root.x + root.w,
        "thumb glides smoothly on keyboard step: {mid:?}"
    );
    rt.advance(0.8);
    let thumb = rect(&mut rt, "sl");
    assert!(
        (thumb.x + thumb.w - (root.x + root.w)).abs() < 0.5,
        "{thumb:?}"
    );
    key(&mut rt, "Home");
    rt.advance(0.8);
    assert!((rect(&mut rt, "sl").x - root.x).abs() < 0.5);
}

#[test]
fn keys_move_a_slider_by_its_step_and_stop_at_the_ends() {
    let mut rt = runtime();
    rt.focus("sl");
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().volume.value(), 55.0);
    key(&mut rt, "PageUp");
    assert_eq!(
        rt.state().volume.value(),
        100.0,
        "ten steps of five from 55 stop at 100"
    );
    key(&mut rt, "ArrowUp");
    assert_eq!(rt.state().volume.value(), 100.0);
    key(&mut rt, "PageDown");
    key(&mut rt, "PageDown");
    key(&mut rt, "ArrowLeft");
    assert_eq!(rt.state().volume.value(), 0.0);
}

#[test]
fn a_drag_past_either_end_sets_the_end_and_escape_goes_back_to_where_it_began() {
    let mut rt = runtime();
    let root = rect(&mut rt, "root");
    let thumb = rect(&mut rt, "sl");
    let y = thumb.y + thumb.h / 2.0;
    rt.pointer_move(thumb.x + 5.0, y);
    rt.pointer_down(thumb.x + 5.0, y);
    rt.pointer_move(root.x + root.w + 200.0, y);
    assert_eq!(rt.state().volume.value(), 100.0);
    rt.pointer_move(root.x - 50.0, y);
    assert_eq!(rt.state().volume.value(), 0.0);
    rt.pointer_move(root.x + 100.0, y);
    assert!(rt.state().volume.is_dragging());
    assert_eq!(
        focused(&rt),
        "sl",
        "the thumb has the focus, so Escape reaches it"
    );
    key(&mut rt, "Escape");
    assert_eq!(rt.state().volume.value(), 50.0);
    rt.pointer_move(root.x + 300.0, y);
    assert_eq!(
        rt.state().volume.value(),
        50.0,
        "the rest of the drag changes nothing"
    );
    rt.pointer_up(root.x + 300.0, y);
    assert!(!rt.state().volume.is_dragging());
    // Escape when nothing is held is not the slider's.
    key(&mut rt, "Escape");
    assert_eq!(rt.state().volume.value(), 50.0);
}

#[test]
fn a_tool_can_adjust_a_slider_and_it_stays_in_range() {
    let mut rt = runtime();
    let id = NodeId(node(&mut rt, "sl")["id"].as_u64().unwrap());
    let ask = |rt: &mut Runtime<Ui>, action, data| {
        rt.a11y_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data,
        })
    };
    assert!(ask(&mut rt, Action::Increment, None));
    assert_eq!(rt.state().volume.value(), 55.0);
    assert!(ask(
        &mut rt,
        Action::SetValue,
        Some(ActionData::NumericValue(500.0))
    ));
    assert_eq!(rt.state().volume.value(), 100.0);
    assert!(ask(
        &mut rt,
        Action::SetValue,
        Some(ActionData::NumericValue(-3.0))
    ));
    assert_eq!(rt.state().volume.value(), 0.0);
    let n = node(&mut rt, "sl");
    assert_eq!(n["now"].as_f64(), Some(0.0));
    assert_eq!(n["max"].as_f64(), Some(100.0));
}

// ---- NumberInput ----

fn type_in(rt: &mut Runtime<Ui>, field: &str, words: &str) {
    assert!(rt.focus(field));
    rt.select_all();
    rt.type_text(words);
}

#[test]
fn what_is_typed_is_the_value_only_after_enter_and_is_rounded_and_limited() {
    let mut rt = runtime();
    type_in(&mut rt, "st:field", "7.26");
    assert_eq!(rt.state().qty.value(), 2.0);
    assert_eq!(rt.state().qty.draft(), Some("7.26"));
    key(&mut rt, "Enter");
    assert_eq!(rt.state().qty.value(), 7.3);
    assert_eq!(rt.state().qty.draft(), None);
    type_in(&mut rt, "st:field", "4,5");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().qty.value(), 4.5);
    type_in(&mut rt, "st:field", "1e3");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().qty.value(), 10.0);
}

#[test]
fn text_that_is_not_a_number_goes_back_to_the_value() {
    let mut rt = runtime();
    type_in(&mut rt, "st:field", "abc");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().qty.value(), 2.0);
    assert_eq!(rt.state().qty.draft(), None);
}

#[test]
fn the_focus_leaving_commits_what_was_typed_but_moving_to_a_button_does_not() {
    let mut rt = runtime();
    type_in(&mut rt, "st:field", "6");
    assert!(rt.focus("st:inc"), "a button of the same number input");
    assert_eq!(rt.state().qty.draft(), Some("6"), "still the person's text");
    assert!(rt.focus("em"));
    assert_eq!(rt.state().qty.value(), 6.0);
    assert_eq!(rt.state().qty.draft(), None);
}

#[test]
fn a_button_steps_from_the_text_and_is_off_at_the_end_of_the_range() {
    let mut rt = runtime();
    type_in(&mut rt, "st:field", "9.5");
    assert!(rt.press_key("st:inc"));
    assert_eq!(rt.state().qty.value(), 10.0);
    assert!(!rt.press_key("st:inc"), "at the top there is nowhere to go");
    assert!(has(&node(&mut rt, "st:inc"), "disabled"));
    rt.focus("st:field");
    key(&mut rt, "ArrowUp");
    assert_eq!(rt.state().qty.value(), 10.0);
    key(&mut rt, "PageDown");
    assert_eq!(rt.state().qty.value(), 0.0);
    assert!(!rt.press_key("st:dec"));
}

#[test]
fn a_stepper_tells_its_range_to_tools() {
    let mut rt = runtime();
    let n = node(&mut rt, "st");
    assert_eq!(
        (n["now"].as_f64(), n["min"].as_f64(), n["max"].as_f64()),
        (Some(2.0), Some(0.0), Some(10.0))
    );
    assert_eq!(n["value"], "2.0");
}

// ---- Labelled field ----

#[test]
fn a_field_with_an_error_says_why_and_is_invalid_and_without_one_it_helps() {
    let mut rt = runtime();
    let n = node(&mut rt, "em");
    assert_eq!(n["description"], "We never share it.");
    assert!(has(&n, "required") && !has(&n, "invalid"));
    assert!(rt.rect_of("ff:help").is_some() && rt.rect_of("ff:error").is_none());
    rt.update(|s, _| s.error = Some("Add an at sign."));
    rt.advance(0.0);
    let n = node(&mut rt, "em");
    assert_eq!(n["description"], "Add an at sign.");
    assert!(has(&n, "invalid"));
    assert_eq!(node(&mut rt, "ff:error")["role"], "alert");
    assert!(rt.rect_of("ff:help").is_none());
}

// ---- Combobox ----

#[test]
fn typing_narrows_the_list_while_the_focus_stays_in_the_field() {
    let mut rt = runtime();
    assert!(rt.rect_of("cb:list").is_none());
    type_in(&mut rt, "cb:field", "ap");
    rt.advance(0.0);
    assert!(rt.rect_of("cb:list").is_some());
    assert!(rt.rect_of("cb:opt:1").is_some() && rt.rect_of("cb:opt:2").is_none());
    assert_eq!(node(&mut rt, "cb:opt:1")["name"], "Apricot");
    assert_eq!(focused(&rt), "cb:field");
    assert!(has(&node(&mut rt, "cb"), "expanded"));
}

#[test]
fn arrows_light_a_suggestion_enter_takes_it_and_escape_closes() {
    let mut rt = runtime();
    type_in(&mut rt, "cb:field", "ap");
    key(&mut rt, "ArrowUp");
    assert!(
        has(&node(&mut rt, "cb:opt:1"), "selected"),
        "up from nothing is the last"
    );
    key(&mut rt, "ArrowDown");
    assert!(
        has(&node(&mut rt, "cb:opt:0"), "selected"),
        "and down from the last is the first"
    );
    key(&mut rt, "Enter");
    assert_eq!(rt.state().combo.text(), "Apple");
    rt.advance(1.0);
    rt.frame();
    assert!(rt.rect_of("cb:list").is_none());
    assert_eq!(focused(&rt), "cb:field");
    type_in(&mut rt, "cb:field", "ch");
    assert!(rt.rect_of("cb:list").is_some());
    key(&mut rt, "Escape");
    rt.advance(1.0);
    rt.frame();
    assert!(rt.rect_of("cb:list").is_none());
    assert_eq!(focused(&rt), "cb:field");
}

#[test]
fn a_list_with_no_match_says_so_and_the_list_closes_when_the_focus_leaves() {
    let mut rt = runtime();
    type_in(&mut rt, "cb:field", "zzz");
    assert_eq!(node(&mut rt, "cb:empty")["role"], "status");
    // Enter with nothing lit takes nothing.
    key(&mut rt, "Enter");
    assert_eq!(rt.state().combo.text(), "zzz");
    rt.focus("em");
    rt.advance(1.0);
    rt.frame();
    assert!(rt.rect_of("cb:list").is_none());
}

#[test]
fn a_press_on_a_suggestion_takes_it_and_the_text_keeps_the_focus() {
    let mut rt = runtime();
    type_in(&mut rt, "cb:field", "an");
    assert!(rt.press_key("cb:opt:0"));
    assert_eq!(rt.state().combo.text(), "Banana");
    assert_eq!(focused(&rt), "cb:field");
}

#[test]
fn a_tool_clicking_a_suggestion_does_what_a_press_on_it_does() {
    let mut rt = runtime();
    type_in(&mut rt, "cb:field", "an");
    let target_node = NodeId(node(&mut rt, "cb:opt:0")["id"].as_u64().unwrap());
    assert!(rt.a11y_action(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node,
        data: None,
    }));
    assert_eq!(rt.state().combo.text(), "Banana");
    rt.advance(1.0);
    rt.frame();
    assert!(
        rt.rect_of("cb:list").is_none(),
        "the list closes as it does for a press"
    );
    assert_eq!(focused(&rt), "cb:field");
}

struct FuzzyComboUi {
    combo: ComboModel,
    events: Vec<ComboEvent>,
}

const FUZZY_OPTIONS: [&str; 9] = [
    "Anna Brown",
    "Cabal",
    "San Francisco",
    "New Abacus",
    "Tokyo",
    "Abel",
    "Ab",
    "Abigail",
    "Toronto",
];

fn fuzzy_combo_view(s: &FuzzyComboUi, cx: &Cx) -> El<FuzzyComboUi> {
    col().key("root").w(400.0).child(
        Combobox::new("cb", "Destination", FUZZY_OPTIONS, "Nothing matches")
            .bind(&s.combo, |st: &mut FuzzyComboUi| &mut st.combo)
            .on_event(|st: &mut FuzzyComboUi, _, ev| {
                st.events.push(ev.clone());
                st.combo.apply(ev);
            })
            .build(cx),
    )
}

fn fuzzy_combo_runtime() -> Runtime<FuzzyComboUi> {
    let mut rt = Runtime::new(
        FuzzyComboUi {
            combo: ComboModel::new(""),
            events: Vec::new(),
        },
        fuzzy_combo_view,
        (400.0, 480.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    rt
}

fn combo_option_names(rt: &mut Runtime<FuzzyComboUi>) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..FUZZY_OPTIONS.len() {
        let k = format!("cb:opt:{i}");
        if rt.rect_of(&k).is_some() {
            out.push(node(rt, &k)["name"].as_str().unwrap_or("").to_string());
        } else {
            break;
        }
    }
    out
}

#[test]
fn combobox_fuzzy_match_ranks_subsequence_hits_by_score() {
    let mut rt = fuzzy_combo_runtime();

    // Subsequence matching: "tky" -> "Tokyo", "sf" / "sfo" -> "San Francisco".
    assert!(rt.focus("cb:field"));
    rt.type_text("tky");
    rt.frame();
    assert_eq!(combo_option_names(&mut rt), vec!["Tokyo"]);
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().combo.text(), "Tokyo");
    assert_eq!(focused(&rt), "cb:field");

    rt.select_all();
    rt.type_text("sfo");
    rt.frame();
    assert_eq!(combo_option_names(&mut rt), vec!["San Francisco"]);

    // Ranking order: exact ("Ab") > prefix ties in original order ("Abel", "Abigail")
    // > word-boundary run ("New Abacus") > mid-word run ("Cabal") > scattered ("Anna Brown").
    rt.select_all();
    rt.type_text("ab");
    rt.frame();
    assert_eq!(
        combo_option_names(&mut rt),
        vec!["Ab", "Abel", "Abigail", "New Abacus", "Cabal", "Anna Brown"]
    );
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().combo.text(), "Ab");

    // Whitespace-only query preserves all options in their original order.
    rt.select_all();
    rt.type_text("   ");
    rt.frame();
    assert_eq!(
        combo_option_names(&mut rt),
        FUZZY_OPTIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect::<Vec<_>>()
    );

    // Non-matching query yields empty status row safely.
    rt.select_all();
    rt.type_text("qqqq");
    rt.frame();
    assert!(combo_option_names(&mut rt).is_empty());
    assert_eq!(node(&mut rt, "cb:empty")["role"], "status");
}

#[test]
fn combobox_suppresses_keys_and_selection_while_ime_composes() {
    let mut rt = fuzzy_combo_runtime();
    assert!(rt.focus("cb:field"));
    rt.type_text("ab");
    rt.frame();
    key(&mut rt, "ArrowDown");
    rt.frame();
    assert!(has(&node(&mut rt, "cb:opt:0"), "selected"));
    assert_eq!(node(&mut rt, "cb:opt:0")["name"], "Ab");

    let events_before = rt.state().events.len();

    // Begin IME composition: field text, open list, and highlight stay intact; no ComboEvent fires.
    assert!(rt.ime_preedit("に", None));
    rt.frame();
    assert_eq!(rt.state().events.len(), events_before);
    assert_eq!(rt.state().combo.text(), "ab");
    assert!(rt.state().combo.is_open());
    assert!(
        rt.tree().to_string().contains(r#""preedit":"に""#),
        "preedit must remain active in the combobox field"
    );

    // Navigation, Enter, and Escape belong to the IME while composing: no Choose/Highlight/Close.
    for k in ["ArrowDown", "ArrowUp", "Home", "End", "Enter", "Escape"] {
        key(&mut rt, k);
        rt.frame();
    }
    assert_eq!(
        rt.state().events.len(),
        events_before,
        "no combobox event may fire while IME preedit is active"
    );
    assert_eq!(rt.state().combo.text(), "ab");
    assert!(rt.state().combo.is_open());
    assert!(has(&node(&mut rt, "cb:opt:0"), "selected"));
    assert!(
        rt.tree().to_string().contains(r#""preedit":"に""#),
        "keys during composition must not destroy preedit"
    );

    // Cancelling composition restores normal Enter selection.
    assert!(rt.ime_cancel());
    rt.frame();
    assert!(!rt.tree().to_string().contains(r#""preedit":"#));
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().combo.text(), "Ab");
    assert!(!rt.state().combo.is_open());

    // Committing text via IME fires a single Edit, filters fuzzily, and lets Enter choose.
    rt.select_all();
    let events_before_commit = rt.state().events.len();
    assert!(rt.ime_preedit("tky", None));
    rt.frame();
    assert_eq!(
        rt.state().events.len(),
        events_before_commit,
        "preedit alone must not fire ComboEvent::Edit"
    );
    assert!(rt.ime_commit("tky"));
    rt.frame();
    assert_eq!(rt.state().combo.text(), "tky");
    assert!(rt.state().combo.is_open());
    assert_eq!(combo_option_names(&mut rt), vec!["Tokyo"]);
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().combo.text(), "Tokyo");
}

#[test]
fn alt_with_an_arrow_is_not_a_move_of_a_radio_group() {
    let mut rt = runtime();
    rt.focus("r:0");
    alt(&mut rt, "ArrowDown");
    assert_eq!(rt.state().plan, Some(0));
}

// ---- RotationRuler ----

struct RulerUi {
    deg: f32,
}

fn ruler_view(s: &RulerUi, cx: &Cx) -> El<RulerUi> {
    col().w(400.0).child(
        RotationRuler::new("rr", "Rotation angle", s.deg)
            .on_change(|s: &mut RulerUi, _, deg| s.deg = deg)
            .build(cx),
    )
}

fn ruler_runtime(initial: f32) -> Runtime<RulerUi> {
    let mut rt = Runtime::new(
        RulerUi { deg: initial },
        ruler_view,
        (400.0, 320.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    rt
}

fn has_interactive_descendant(n: &Value) -> bool {
    let Some(children) = n["children"].as_array() else {
        return false;
    };
    for child in children {
        if child["role"] == "button"
            || list(child, "actions")
                .iter()
                .any(|a| a == "focus" || a == "click")
            || has_interactive_descendant(child)
        {
            return true;
        }
    }
    false
}

#[test]
fn rotation_ruler_slider_has_no_interactive_button_descendants_and_exposes_range() {
    let mut rt = ruler_runtime(-6.0);
    let slider = node(&mut rt, "rr");
    assert_eq!(slider["role"], "slider");
    assert_eq!(slider["name"], "Rotation angle");
    assert_eq!(
        (
            slider["now"].as_f64(),
            slider["min"].as_f64(),
            slider["max"].as_f64(),
        ),
        (Some(-6.0), Some(-45.0), Some(45.0))
    );
    assert_eq!(slider["value"], "-6.0°");
    assert!(
        !has_interactive_descendant(&slider),
        "Role::Slider must not nest interactive buttons or focusable controls: {slider}"
    );
    // Nudge buttons live outside the slider and still work.
    assert_eq!(node(&mut rt, "rr-nudge-2")["role"], "button");
    assert!(rt.press_key("rr-nudge-2"));
    assert_eq!(rt.state().deg, 0.0);
}

#[test]
fn rotation_ruler_responds_to_arrows_shift_home_end_and_zero() {
    let mut rt = ruler_runtime(-6.0);
    assert!(rt.focus("rr"), "slider track must be focusable");
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().deg, -5.0);
    key(&mut rt, "ArrowUp");
    assert_eq!(rt.state().deg, -4.0);
    key(&mut rt, "ArrowLeft");
    assert_eq!(rt.state().deg, -5.0);
    key(&mut rt, "ArrowDown");
    assert_eq!(rt.state().deg, -6.0);
    rt.key_down(&KeyEvent::new("ArrowRight").shift());
    assert_eq!(rt.state().deg, -1.0);
    rt.key_down(&KeyEvent::new("ArrowLeft").shift());
    assert_eq!(rt.state().deg, -6.0);
    alt(&mut rt, "ArrowRight");
    assert_eq!(rt.state().deg, -6.0, "Alt+Arrow must not step the slider");
    key(&mut rt, "Home");
    assert_eq!(rt.state().deg, -45.0);
    key(&mut rt, "End");
    assert_eq!(rt.state().deg, 45.0);
    key(&mut rt, "0");
    assert_eq!(rt.state().deg, 0.0);
}

#[test]
fn rotation_ruler_responds_to_accesskit_adjust_actions() {
    let mut rt = ruler_runtime(-6.0);
    let id = NodeId(node(&mut rt, "rr")["id"].as_u64().unwrap());
    let ask = |rt: &mut Runtime<RulerUi>, action, data| {
        rt.a11y_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data,
        })
    };
    assert!(ask(&mut rt, Action::Increment, None));
    assert_eq!(rt.state().deg, -5.0);
    assert!(ask(&mut rt, Action::Decrement, None));
    assert_eq!(rt.state().deg, -6.0);
    assert!(ask(
        &mut rt,
        Action::SetValue,
        Some(ActionData::NumericValue(18.0))
    ));
    assert_eq!(rt.state().deg, 18.0);
    assert!(ask(
        &mut rt,
        Action::SetValue,
        Some(ActionData::NumericValue(120.0))
    ));
    assert_eq!(rt.state().deg, 45.0);
    assert!(ask(
        &mut rt,
        Action::SetValue,
        Some(ActionData::NumericValue(-120.0))
    ));
    assert_eq!(rt.state().deg, -45.0);
    let slider = node(&mut rt, "rr");
    assert_eq!(slider["now"].as_f64(), Some(-45.0));
    assert_eq!(slider["value"], "-45.0°");
}
