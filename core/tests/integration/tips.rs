//! Tooltips that wrap at a width and show on elements that are disabled.

use serde_json::Value;
use weft_core::{Cx, El, Runtime, col, el, text};

const LONG: &str = "This button is off until a name has been typed into the field above it, \
                    and a name has to be at least three letters long to be accepted here.";

struct App;

fn view(_: &App, _: &Cx) -> El<App> {
    col()
        .pad(20.0)
        .gap(20.0)
        .child(el().key("short").size(80.0, 24.0).tooltip("Saves"))
        .child(el().key("long").size(80.0, 24.0).tooltip(LONG))
        .child(
            el().key("narrow")
                .size(80.0, 24.0)
                .tooltip(LONG)
                .tooltip_max_width(120.0),
        )
        .child(
            el().key("off")
                .size(80.0, 24.0)
                .disabled(true)
                .tooltip("Type a name first"),
        )
        .child(
            col()
                .key("group off")
                .disabled(true)
                .tooltip("The whole group is off")
                .child(el().key("inside off").size(80.0, 24.0)),
        )
}

fn rt() -> Runtime<App> {
    Runtime::new(App, view, (500.0, 400.0), 1.0, false)
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

/// Rests the pointer on the element and waits for its tooltip: its box.
fn tip_of(rt: &mut Runtime<App>, key: &str) -> weft_core::Rect {
    rt.pointer_move(480.0, 380.0);
    rt.advance(1.0);
    let r = rt.rect_of(key).unwrap();
    rt.pointer_move(r.center().x, r.center().y);
    rt.advance(1.0);
    assert!(rt.tooltip_shown(), "{key} shows its tooltip");
    rt.rect_of("weft-tooltip").expect("the tooltip is there")
}

#[test]
fn a_short_tooltip_is_one_line_and_a_long_one_wraps_at_the_most_it_may_be() {
    let mut rt = rt();
    let short = tip_of(&mut rt, "short");
    let long = tip_of(&mut rt, "long");
    assert!(short.w < 100.0, "{short:?}");
    // The box is the most wide it may be, and the words go on more lines.
    assert!(long.w <= 280.0 && long.w > 250.0, "{long:?}");
    assert!(
        long.h >= short.h + 2.0 * 16.0,
        "{long:?} is taller than {short:?}"
    );
}

#[test]
fn a_cut_text_shows_itself_whole_and_a_whole_one_says_nothing_more() {
    fn view(_: &App, _: &Cx) -> El<App> {
        let line = |key: &'static str, words: &str| {
            text(words)
                .key(key)
                .w(120.0)
                .max_lines(1)
                .tooltip_when_cut()
        };
        col()
            .pad(20.0)
            .gap(20.0)
            .child(line("whole", "Saves"))
            .child(line("cut", LONG))
            .child(line("own", LONG).tooltip("Its own words"))
    }
    let mut rt = Runtime::new(App, view, (500.0, 400.0), 1.0, false);
    let r = rt.rect_of("whole").unwrap();
    rt.pointer_move(r.center().x, r.center().y);
    rt.advance(1.0);
    assert!(!rt.tooltip_shown(), "all of it shows already");
    tip_of(&mut rt, "cut");
    assert_eq!(find(&rt.tree(), "weft-tooltip").unwrap()["label"], LONG);
    tip_of(&mut rt, "own");
    let tree = rt.tree();
    assert_eq!(
        find(&tree, "weft-tooltip").unwrap()["label"],
        "Its own words"
    );
}

#[test]
fn a_tooltip_names_its_own_most_width() {
    let mut rt = rt();
    let wide = tip_of(&mut rt, "long");
    let narrow = tip_of(&mut rt, "narrow");
    assert!(narrow.w <= 120.0, "{narrow:?}");
    assert!(narrow.w > 100.0, "{narrow:?} is as wide as it may be");
    assert!(narrow.h > wide.h, "{narrow:?} wraps more than {wide:?}");
    // The words are all there, whatever the width.
    let tree = rt.tree();
    let tip = find(&tree, "weft-tooltip").unwrap();
    assert_eq!(tip["label"], LONG);
}

#[test]
fn a_disabled_element_shows_its_tooltip() {
    let mut rt = rt();
    let tip = tip_of(&mut rt, "off");
    assert!(tip.w > 100.0);
    let tree = rt.tree();
    let said = find(&tree, "weft-tooltip").unwrap();
    assert_eq!(said["label"], "Type a name first");
    // It is by the element, as any tooltip is.
    let off = rt.rect_of("off").unwrap();
    assert_eq!(tip.y, off.bottom() + 6.0);
    // A press on it does nothing, and hides the tooltip as any press does.
    rt.pointer_down(off.center().x, off.center().y);
    assert!(!rt.tooltip_shown());
}

#[test]
fn something_in_a_disabled_group_shows_the_tooltip_of_the_group() {
    let mut rt = rt();
    tip_of(&mut rt, "inside off");
    let tree = rt.tree();
    assert_eq!(
        find(&tree, "weft-tooltip").unwrap()["label"],
        "The whole group is off"
    );
}

#[test]
fn non_finite_or_negative_tooltip_delay_and_width_settle_to_idle_and_valid_bounds() {
    use weft_core::Theme;
    use weft_platform::Scene;

    fn bad_width_view(_: &(), _: &Cx) -> El<()> {
        col()
            .pad(20.0)
            .gap(20.0)
            .child(
                el().key("nan-w")
                    .size(80.0, 24.0)
                    .tooltip(LONG)
                    .tooltip_max_width(f32::NAN),
            )
            .child(
                el().key("neg-w")
                    .size(80.0, 24.0)
                    .tooltip(LONG)
                    .tooltip_max_width(-40.0),
            )
            .child(
                el().key("zero-w")
                    .size(80.0, 24.0)
                    .tooltip(LONG)
                    .tooltip_max_width(0.0),
            )
            .child(
                el().key("inf-w")
                    .size(80.0, 24.0)
                    .tooltip(LONG)
                    .tooltip_max_width(f32::INFINITY),
            )
    }

    for delay in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
        let mut rt = rt();
        let mut theme = Theme::light();
        theme.motion.tooltip_delay = delay;
        rt.set_theme(theme);
        let r = rt.rect_of("short").unwrap();
        rt.pointer_move(r.center().x, r.center().y);
        rt.advance(1.0 / 60.0);
        assert!(rt.tooltip_shown(), "delay {delay}: tooltip should show");
        assert_eq!(
            Scene::wake_delay(&rt),
            None,
            "delay {delay}: wake_delay must settle to None (0 Hz idle)"
        );
    }

    let mut rt = Runtime::new((), bad_width_view, (500.0, 400.0), 1.0, false);
    for key in ["nan-w", "neg-w", "zero-w", "inf-w"] {
        rt.pointer_move(480.0, 380.0);
        rt.advance(1.0);
        let r = rt.rect_of(key).unwrap();
        rt.pointer_move(r.center().x, r.center().y);
        rt.advance(1.0);
        assert!(rt.tooltip_shown(), "{key} shown");
        let tip = rt.rect_of("weft-tooltip").expect("tooltip placed");
        assert!(
            tip.w.is_finite() && tip.h.is_finite() && tip.w > 200.0 && tip.w <= 280.0,
            "{key}: fallback width {tip:?}"
        );
    }
}

#[test]
fn empty_deleted_and_leaving_tooltip_targets_never_wake_or_render() {
    use weft_core::Transition;
    use weft_core::motion::Motion;
    use weft_platform::Scene;

    struct State {
        present: bool,
        leaving_present: bool,
        text: String,
    }

    fn dyn_view(s: &State, _: &Cx) -> El<State> {
        let mut root = col()
            .pad(20.0)
            .gap(20.0)
            .child(el().key("empty").size(80.0, 24.0).tooltip(""))
            .child(el().key("blank").size(80.0, 24.0).tooltip("   \t\n "))
            .child(el().key("dyn").size(80.0, 24.0).tooltip(s.text.clone()));
        if s.leaving_present {
            root = root.child(
                el().key("fading")
                    .size(80.0, 24.0)
                    .tooltip("Fading out")
                    .exit(Transition::fade(Motion::ease(0.5))),
            );
        }
        if s.present {
            root = root.child(el().key("vanish").size(80.0, 24.0).tooltip("Temporary"));
        }
        root
    }

    let mut rt = Runtime::new(
        State {
            present: true,
            leaving_present: true,
            text: "Ready".into(),
        },
        dyn_view,
        (400.0, 300.0),
        1.0,
        false,
    );

    // Empty and whitespace-only tooltips never schedule a wakeup or render.
    for key in ["empty", "blank"] {
        let r = rt.rect_of(key).unwrap();
        rt.pointer_move(r.center().x, r.center().y);
        assert_eq!(Scene::wake_delay(&rt), None, "{key}: no wakeup");
        rt.advance(1.0);
        assert!(!rt.tooltip_shown(), "{key}: never shown");
        assert!(rt.rect_of("weft-tooltip").is_none(), "{key}: no box");
    }

    // Deleted target while waiting: clears wake_delay and never shows.
    let r = rt.rect_of("vanish").unwrap();
    rt.pointer_move(r.center().x, r.center().y);
    assert!(Scene::wake_delay(&rt).is_some());
    rt.update(|s, _| s.present = false);
    rt.tree();
    assert_eq!(
        Scene::wake_delay(&rt),
        None,
        "deleted target must not leak wakeups"
    );
    rt.advance(1.0);
    assert!(!rt.tooltip_shown());
    assert!(rt.rect_of("weft-tooltip").is_none());

    // Leaving target while waiting: clears wake_delay and never shows.
    let r = rt.rect_of("fading").unwrap();
    rt.pointer_move(r.center().x, r.center().y);
    assert!(Scene::wake_delay(&rt).is_some());
    rt.update(|s, _| s.leaving_present = false);
    rt.tree();
    assert_eq!(
        Scene::wake_delay(&rt),
        None,
        "leaving target must not leak wakeups"
    );
    rt.advance(0.1);
    assert!(!rt.tooltip_shown());
    assert!(rt.rect_of("weft-tooltip").is_none());

    // Live tooltip whose text becomes whitespace while shown clears cleanly.
    let r = rt.rect_of("dyn").unwrap();
    rt.pointer_move(r.center().x, r.center().y);
    rt.advance(1.0);
    assert!(rt.tooltip_shown());
    assert!(rt.rect_of("weft-tooltip").is_some());
    rt.update(|s, _| s.text = "   ".into());
    rt.tree();
    assert!(!rt.tooltip_shown());
    rt.advance(1.0);
    rt.advance(1.0);
    assert!(rt.rect_of("weft-tooltip").is_none());
    assert_eq!(Scene::wake_delay(&rt), None);
}

/// Puts the pointer in the middle of `key`, or on the empty corner.
fn point(rt: &mut Runtime<App>, key: Option<&str>) {
    let at = key.map_or(weft_core::Point::new(480.0, 380.0), |k| {
        rt.rect_of(k).unwrap().center()
    });
    rt.pointer_move(at.x, at.y);
}

#[test]
fn once_one_tooltip_is_up_a_neighbour_shows_its_own_at_once() {
    let mut rt = rt();
    tip_of(&mut rt, "short");
    // Across the gap between the two, then on the neighbour.
    point(&mut rt, None);
    rt.advance(0.1);
    assert!(!rt.tooltip_shown(), "it leaves with the pointer");
    point(&mut rt, Some("narrow"));
    assert!(rt.tooltip_shown(), "no second wait");

    // Away for longer than the grace, the wait is back.
    point(&mut rt, None);
    rt.advance(1.0);
    point(&mut rt, Some("short"));
    rt.advance(0.1);
    assert!(!rt.tooltip_shown());
}

#[test]
fn a_press_ends_the_warmth() {
    let mut rt = rt();
    tip_of(&mut rt, "short");
    let r = rt.rect_of("short").unwrap();
    rt.pointer_down(r.center().x, r.center().y);
    rt.pointer_up(r.center().x, r.center().y);
    point(&mut rt, Some("narrow"));
    rt.advance(0.1);
    assert!(!rt.tooltip_shown());
}
