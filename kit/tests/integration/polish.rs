//! Verifies #88 system settings (accent, DisplayP3 wide color, larger text, high contrast,
//! reduced transparency) and interruptible mid-flight spring retargeting across `weft-kit`.

use weft::{Color, ColorExt, Cx, El, Runtime, SystemSettings, col};
use weft_kit::{
    Button, CardFolder, Check, Checkbox, DesignSystemGallery, GenUiRenderer, ProgressBar,
    Segmented, Sidebar, SidebarModel, SidebarRow, SidebarSection, Slider, SliderModel, Switch,
    SystemProfile, TabItem, Tabs,
};

struct State {
    on: bool,
    checked: Check,
    tab: usize,
    seg: usize,
    progress: f64,
    slider: SliderModel,
    sidebar: SidebarModel,
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let t = cx.theme();
    col()
        .fill(t.colors.page)
        .pad(12.0)
        .gap(8.0)
        .child(
            Switch::new("sw", "Notifications")
                .on(s.on)
                .on_change(|s: &mut State, _, v| s.on = v)
                .build(cx),
        )
        .child(
            Checkbox::new("chk", "Accept")
                .state(s.checked)
                .on_change(|s: &mut State, _, v| s.checked = v)
                .build(cx),
        )
        .child(
            Tabs::new("tabs", "Views", [TabItem::new("One"), TabItem::new("Two")])
                .selected(s.tab)
                .on_select(|s: &mut State, _, i| s.tab = i)
                .build(cx),
        )
        .child(
            Segmented::new("seg", "Mode", ["Day", "Night"])
                .selected(Some(s.seg))
                .on_select(|s: &mut State, _, i| s.seg = i)
                .build(cx),
        )
        .child(
            ProgressBar::new("prog", "Build")
                .value(Some(s.progress))
                .build(cx),
        )
        .child(
            Slider::new("sl", "Volume")
                .value(s.slider.value())
                .on_event(|s: &mut State, _, ev| s.slider.apply(ev))
                .build(cx),
        )
        .child(
            Sidebar::new(
                "side",
                "Nav",
                "Toggle sidebar",
                [SidebarSection::new(
                    "s1",
                    "Main",
                    [SidebarRow::new("a", "Inbox")],
                )],
            )
            .bind(&s.sidebar, |s: &mut State| &mut s.sidebar)
            .build(cx),
        )
        .child(Button::new("btn", "Save").build(cx))
}

fn app() -> Runtime<State> {
    let mut rt = Runtime::new(
        State {
            on: false,
            checked: Check::Off,
            tab: 0,
            seg: 0,
            progress: 0.25,
            slider: SliderModel::new(20.0),
            sidebar: SidebarModel::new(),
        },
        view,
        (640.0, 480.0),
        2.0,
        false,
    );
    rt.frame();
    rt
}

#[test]
fn spring_retargeting_is_smooth_and_interruptible_across_kit_controls() {
    let mut rt = app();
    // Flip switch on and advance mid-flight.
    assert!(rt.press_key("sw"));
    rt.advance(1.0 / 60.0);
    rt.advance(1.0 / 60.0);
    rt.frame();
    assert!(rt.is_animating(), "switch knob spring should be in flight");

    // Retarget switch back off mid-flight, switch tab, segment, progress, and sidebar.
    assert!(rt.press_key("sw"));
    rt.update(|s, _| {
        s.tab = 1;
        s.seg = 1;
        s.progress = 0.85;
        s.sidebar.set_collapsed(true);
    });
    rt.advance(1.0 / 60.0);
    rt.frame();
    assert!(
        rt.is_animating(),
        "retargeted springs should animate smoothly"
    );

    // Settle all springs and confirm they come cleanly to rest.
    for _ in 0..120 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(!rt.is_moving(), "all kit springs should settle cleanly");

    // Under reduced motion, positional/size springs snap immediately (only brief colour fades run).
    rt.set_reduced_motion(true);
    let side_collapsed = rt.rect_of("side").unwrap().w;
    rt.update(|s, _| {
        s.on = true;
        s.progress = 0.4;
        s.sidebar.set_collapsed(false);
    });
    rt.frame();
    let side_open = rt.rect_of("side").unwrap().w;
    assert!(
        side_open > side_collapsed + 100.0,
        "reduced motion must snap sidebar width immediately ({side_collapsed} -> {side_open})"
    );
    // Any brief reduced-motion colour fade finishes within 100 ms.
    for _ in 0..8 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(
        !rt.is_moving(),
        "reduced motion fades should finish promptly"
    );
}

#[test]
fn system_settings_apply_accent_contrast_text_scale_transparency_and_wide_color() {
    let mut rt = app();
    let base_text = rt.theme().text.md.size;

    rt.set_system(SystemSettings {
        accent: Some([220, 60, 140]),
        text_scale: 1.4,
        more_contrast: true,
        reduce_transparency: true,
        wide_color: true,
        ..SystemSettings::default()
    });
    rt.frame();

    let t = rt.theme();
    assert!((t.text.md.size - base_text * 1.4).abs() < 0.01);
    assert!(rt.system().wide_color);
    assert!(rt.system().reduce_transparency);

    // High contrast must raise text (>= 7.0), lines (>= 4.5), and accent/semantic tones (>= 4.5).
    let surfaces = [
        t.colors.page,
        t.colors.raised,
        t.colors.sunken,
        t.colors.overlay,
    ];
    let min_contrast = |col: Color| {
        surfaces
            .iter()
            .map(|s| col.with_alpha(1.0).contrast(*s))
            .fold(f32::INFINITY, f32::min)
    };
    assert!(min_contrast(t.colors.text_body) >= 7.0 - 0.05);
    assert!(min_contrast(t.colors.accent) >= 4.5 - 0.05);
    assert!(min_contrast(t.colors.danger) >= 4.5 - 0.05);
    assert!(min_contrast(t.colors.warning) >= 4.5 - 0.05);
    assert!(min_contrast(t.colors.success) >= 4.5 - 0.05);
    assert!(t.colors.focus_ring.a >= 0.9);
}

#[test]
fn text_scale_scales_token_scaled_widgets_in_tokens_suite_kinetic_tactile_and_agent_studio() {
    fn find_by_key<'a>(node: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        if node.get("key").and_then(|v| v.as_str()) == Some(key) {
            return Some(node);
        }
        node.get("children")?
            .as_array()?
            .iter()
            .find_map(|c| find_by_key(c, key))
    }

    fn collect_text_heights(node: &serde_json::Value, out: &mut Vec<(String, f64)>) {
        if let Some(txt) = node.get("text").and_then(|v| v.as_str())
            && !txt.is_empty()
            && let Some(h) = node.pointer("/bounds/h").and_then(|v| v.as_f64())
        {
            out.push((txt.to_string(), h));
        }
        if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
            for c in children {
                collect_text_heights(c, out);
            }
        }
    }

    fn scaled_view(_: &(), cx: &Cx) -> El<()> {
        let t = cx.theme();
        col()
            .fill(t.colors.page)
            .pad(12.0)
            .gap(16.0)
            .child(DesignSystemGallery::new("in-sys", SystemProfile::presets(), 0).build(cx))
            .child(CardFolder::new("be-folder", "Weft Core", "3 Rust crates", true).build(cx))
            .child(
                GenUiRenderer::new(
                    "as-genui",
                    "metric|Release v0.2|Ready|190+ parts\ncallout|success|Zero warnings.\nkv|Target|macOS Metal\nactions|Ship|Export",
                    0,
                )
                .build(cx),
            )
    }

    let mut rt = Runtime::new((), scaled_view, (1000.0, 2200.0), 1.0, false);
    rt.frame();
    let tree_1x = rt.tree();

    rt.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    rt.frame();
    let tree_2x = rt.tree();

    for key in ["in-sys", "be-folder", "as-genui"] {
        let n1 = find_by_key(&tree_1x, key).unwrap_or_else(|| panic!("missing {key} at 1.0x"));
        let n2 = find_by_key(&tree_2x, key).unwrap_or_else(|| panic!("missing {key} at 2.0x"));
        let mut h1 = Vec::new();
        let mut h2 = Vec::new();
        collect_text_heights(n1, &mut h1);
        collect_text_heights(n2, &mut h2);
        assert!(!h1.is_empty(), "{key}: expected text nodes at 1.0x");
        assert_eq!(
            h1.len(),
            h2.len(),
            "{key}: text node count changed between 1.0x and 2.0x"
        );
        for ((txt1, height1), (txt2, height2)) in h1.iter().zip(h2.iter()) {
            assert_eq!(txt1, txt2, "{key}: text mismatch");
            let ratio = height2 / height1;
            assert!(
                ratio > 1.5,
                "{key} text {:?} failed WCAG 1.4.4 scaling: 1x={height1:.2}px, 2x={height2:.2}px (ratio={ratio:.2}x)",
                txt1
            );
        }
    }
}

/// The segments of one track are equally wide, and wide enough for the widest words: with room
/// for them none ends in "…", whichever letters they are of.
#[test]
fn a_segment_shows_all_of_its_words() {
    const WORDS: [&[&str]; 4] = [
        &["None", "Some", "Full"],
        &["Fast", "Medium", "Slow"],
        &["Center", "Top", "Left", "Random"],
        &["WMW", "\u{4e00}\u{65e5}\u{4e2d}\u{6587}"],
    ];
    fn tracks(_: &(), cx: &Cx) -> El<()> {
        col()
            .align(weft::Align::Start)
            .gap(8.0)
            .children(WORDS.iter().enumerate().map(|(i, words)| {
                Segmented::new(format!("t{i}"), "Pick", words.iter().copied())
                    .selected(Some(1))
                    .build(cx)
            }))
    }
    for text_scale in [1.0, 2.0] {
        let mut rt = Runtime::new((), tracks, (1200.0, 600.0), 1.0, false);
        rt.set_system(SystemSettings {
            text_scale,
            ..SystemSettings::default()
        });
        rt.frame();
        let frame = rt.frame();
        let drawn: usize = frame
            .cmds
            .iter()
            .map(|c| match c {
                weft_gfx::Cmd::Text { layout, .. } => layout.glyphs.len(),
                _ => 0,
            })
            .sum();
        let wanted: usize = WORDS
            .iter()
            .flat_map(|w| w.iter())
            .map(|w| w.chars().count())
            .sum();
        assert_eq!(drawn, wanted, "words are cut at {text_scale}x");
    }
}

/// In a room too narrow for its words a track stays inside it, and the words end in "…".
#[test]
fn a_track_in_a_narrow_room_stays_inside_it() {
    fn narrow(_: &(), cx: &Cx) -> El<()> {
        weft::row().key("room").w(150.0).child(
            Segmented::new("t", "Pick", ["Center", "Medium", "Random"])
                .selected(Some(1))
                .build(cx),
        )
    }
    let mut rt = Runtime::new((), narrow, (600.0, 200.0), 1.0, false);
    rt.frame();
    let room = rt.rect_of("room").expect("the room");
    let track = rt.rect_of("t").expect("the track");
    assert!(
        track.x + track.w <= room.x + room.w + 0.5,
        "{track:?} in {room:?}"
    );
    let cells: Vec<_> = (0..3)
        .map(|i| rt.rect_of(&format!("t:{i}")).expect("a segment"))
        .collect();
    for c in &cells {
        assert!((c.w - cells[0].w).abs() < 1.0, "uneven: {cells:?}");
        assert!(c.x + c.w <= track.x + track.w + 0.5, "{c:?} in {track:?}");
    }
}
