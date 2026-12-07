//! Behavioral, `0 Hz` idle, `reduced_motion`, and `text_scale` integration tests for
//! [`AnimatedText`], [`ScrollProgress`], [`OrgChart`], [`SlopeChart`], [`BridgeWaterfall`],
//! and [`GeoMap`].

#![forbid(unsafe_code)]

use weft::{Cx, El, KeyEvent, Mods, Point, Runtime, ScrollState, Size, SystemSettings, col};
use weft_kit::{
    AnimatedText, BridgeWaterfall, GeoArc, GeoMap, GeoPin, GeoPoint, OrgChart, OrgNode,
    ScrollProgress, ScrollProgressEdge, SlopeChart, SlopeItem, TextEffect, Tone, WaterfallBar,
};

struct State {
    text_progress: f32,
    text_trigger: u64,
    scroll_offset: f32,
    org_selected: Option<String>,
    org_collapsed: Vec<String>,
    slope_selected: Option<String>,
    waterfall_selected: Option<String>,
    map_selected: Option<String>,
}

fn sample_org() -> OrgNode {
    OrgNode::new("ceo", "Elena Rostova", "Chief Executive")
        .department("Executive")
        .tone(Tone::Accent)
        .child(
            OrgNode::new("eng", "Marcus Chen", "VP Engineering")
                .department("Core")
                .tone(Tone::Success)
                .child(OrgNode::new("gpu", "Sora Sato", "Graphics Lead").tone(Tone::Accent))
                .child(OrgNode::new("a11y", "Nadia Al-Mansoor", "A11y Lead").tone(Tone::Warning)),
        )
        .child(
            OrgNode::new("des", "Clara Lindqvist", "VP Design")
                .department("Systems")
                .tone(Tone::Warning),
        )
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let scroll_state = ScrollState {
        offset: Point::new(0.0, s.scroll_offset),
        content: Size::new(600.0, 1200.0),
        viewport: Size::new(600.0, 400.0),
        at_end: s.scroll_offset >= 800.0,
    };

    col()
        .w(800.0)
        .gap(12.0)
        .child(
            AnimatedText::new("at-blur", "Weft native GPU text")
                .effect(TextEffect::BlurIn)
                .progress(s.text_progress)
                .trigger(s.text_trigger)
                .build(cx),
        )
        .child(
            AnimatedText::new("at-split", "Zero idle wakeups")
                .effect(TextEffect::WordSplit)
                .progress(s.text_progress)
                .trigger(s.text_trigger)
                .build(cx),
        )
        .child(
            AnimatedText::new("at-type", "Typewriter preview")
                .effect(TextEffect::Typewriter)
                .progress(s.text_progress)
                .build(cx),
        )
        .child(
            AnimatedText::new("at-scramble", "DECRYPTED SIGNAL")
                .effect(TextEffect::Scramble)
                .progress(s.text_progress)
                .tone(Tone::Accent)
                .build(cx),
        )
        .child(
            ScrollProgress::new("sp-top", "Article progress", scroll_state)
                .edge(ScrollProgressEdge::Top)
                .show_percent(true)
                .milestones([0.25, 0.5, 0.75])
                .build(cx),
        )
        .child(
            ScrollProgress::from_ratio("sp-side", "Sidebar reading progress", 0.65)
                .edge(ScrollProgressEdge::Right)
                .length(96.0)
                .build(cx),
        )
        .child(
            OrgChart::new("org", "Engineering organization", sample_org())
                .selected(s.org_selected.clone())
                .collapsed(s.org_collapsed.iter().cloned())
                .on_select(|st: &mut State, _, id| st.org_selected = Some(id))
                .on_toggle(|st: &mut State, _, id| {
                    if let Some(pos) = st.org_collapsed.iter().position(|x| x == &id) {
                        st.org_collapsed.remove(pos);
                    } else {
                        st.org_collapsed.push(id);
                    }
                })
                .build(cx),
        )
        .child(
            SlopeChart::new(
                "slope",
                "Retention shift",
                "Q1",
                "Q4",
                [
                    SlopeItem::new("ent", "Enterprise", 62.0, 84.0),
                    SlopeItem::new("team", "Teams", 48.0, 56.0),
                    SlopeItem::new("free", "Starter", 34.0, 29.0),
                ],
            )
            .value_suffix("%")
            .selected(s.slope_selected.clone())
            .on_select(|st: &mut State, _, id| st.slope_selected = Some(id))
            .build(cx),
        )
        .child(
            BridgeWaterfall::new(
                "wf",
                "Quarterly MRR bridge",
                [
                    WaterfallBar::total("start", "Start", 120.0),
                    WaterfallBar::delta("new", "New", 44.0),
                    WaterfallBar::delta("exp", "Expand", 28.0),
                    WaterfallBar::delta("churn", "Churn", -16.0),
                    WaterfallBar::subtotal("end", "End"),
                ],
            )
            .value_prefix("$")
            .value_suffix("k")
            .selected(s.waterfall_selected.clone())
            .on_select(|st: &mut State, _, id| st.waterfall_selected = Some(id))
            .build(cx),
        )
        .child(
            GeoMap::new("geo", "Global edge clusters")
                .pins([
                    GeoPin::new("sfo", "San Francisco", 37.77, -122.42)
                        .metric("11 ms")
                        .tone(Tone::Accent),
                    GeoPin::new("fra", "Frankfurt", 50.11, 8.68)
                        .metric("14 ms")
                        .tone(Tone::Success),
                    GeoPin::new("nrt", "Tokyo", 35.68, 139.69)
                        .metric("19 ms")
                        .tone(Tone::Warning),
                ])
                .arcs([
                    GeoArc::new(GeoPoint::new(37.77, -122.42), GeoPoint::new(50.11, 8.68))
                        .tone(Tone::Accent),
                    GeoArc::new(GeoPoint::new(50.11, 8.68), GeoPoint::new(35.68, 139.69))
                        .tone(Tone::Success),
                ])
                .selected(s.map_selected.clone())
                .on_select(|st: &mut State, _, id| st.map_selected = Some(id))
                .build(cx),
        )
}

fn new_rt() -> Runtime<State> {
    Runtime::new(
        State {
            text_progress: 1.0,
            text_trigger: 0,
            scroll_offset: 320.0,
            org_selected: Some("ceo".into()),
            org_collapsed: Vec::new(),
            slope_selected: Some("ent".into()),
            waterfall_selected: Some("new".into()),
            map_selected: Some("sfo".into()),
        },
        view,
        (900.0, 2200.0),
        1.0,
        false,
    )
}

#[test]
fn all_five_components_interact_and_settle_to_zero_hz_idle() {
    let mut rt = new_rt();
    let dl = rt.frame();
    assert!(!dl.cmds.is_empty());

    // Settle one-shot entrance transitions and prove strict 0 Hz idle.
    for _ in 0..90 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(
        !rt.is_moving() && !rt.is_animating(),
        "settled frame must have zero active animations or idle wakeups"
    );

    // OrgChart selection + collapse hides descendants cleanly.
    assert!(rt.rect_of("org:node-gpu").is_some());
    assert!(rt.press_key("org:node-eng"));
    assert_eq!(rt.state().org_selected.as_deref(), Some("eng"));
    assert!(rt.press_key("org:toggle-eng"));
    rt.frame();
    assert!(rt.state().org_collapsed.contains(&"eng".to_string()));
    assert!(rt.rect_of("org:node-gpu").is_none());

    // SlopeChart pointer + keyboard selection.
    assert!(rt.press_key("slope:item-free"));
    assert_eq!(rt.state().slope_selected.as_deref(), Some("free"));
    rt.focus("slope:item-free");
    rt.key_down(&KeyEvent {
        key: "ArrowRight".into(),
        mods: Mods::default(),
    });
    assert_eq!(rt.state().slope_selected.as_deref(), Some("ent"));

    // BridgeWaterfall pointer + keyboard selection.
    assert!(rt.press_key("wf:bar-churn"));
    assert_eq!(rt.state().waterfall_selected.as_deref(), Some("churn"));
    rt.focus("wf:bar-churn");
    rt.key_down(&KeyEvent {
        key: "ArrowRight".into(),
        mods: Mods::default(),
    });
    assert_eq!(rt.state().waterfall_selected.as_deref(), Some("end"));

    // GeoMap pin + chip selection and keyboard arrow navigation.
    assert!(rt.press_key("geo:pin-fra"));
    assert_eq!(rt.state().map_selected.as_deref(), Some("fra"));
    rt.focus("geo:pin-fra");
    rt.key_down(&KeyEvent {
        key: "ArrowRight".into(),
        mods: Mods::default(),
    });
    assert_eq!(rt.state().map_selected.as_deref(), Some("nrt"));

    // Re-triggering AnimatedText plays one-shot transitions and settles back to 0 Hz idle.
    rt.update(|s, _| {
        s.text_trigger += 1;
        s.text_progress = 0.6;
        s.scroll_offset = 600.0;
    });
    rt.frame();
    assert!(
        rt.is_animating(),
        "re-triggered AnimatedText should animate"
    );
    for _ in 0..90 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(
        !rt.is_moving() && !rt.is_animating(),
        "components must return to strict 0 Hz idle after settling"
    );
}

#[test]
fn reduced_motion_and_large_text_scale_are_respected() {
    let mut rt = new_rt();
    rt.set_reduced_motion(true);
    rt.set_system(SystemSettings {
        text_scale: 1.35,
        ..SystemSettings::default()
    });
    rt.update(|s, _| {
        s.text_progress = 0.5;
        s.text_trigger += 1;
        s.scroll_offset = 400.0;
    });
    let dl = rt.frame();
    assert!(!dl.cmds.is_empty());

    // Under reduced motion, AnimatedText & ScrollProgress must not trigger spatial springs
    // or lingering animation loops.
    assert!(
        !rt.is_moving() && !rt.is_animating(),
        "reduced_motion render must settle immediately at 0 Hz idle"
    );

    // OrgChart cards must scale vertically to fit larger text without collapsing.
    let ceo_rect = rt.rect_of("org:node-ceo").expect("ceo card rect");
    assert!(
        ceo_rect.h > 70.0,
        "org card height should scale with text_scale"
    );
}
