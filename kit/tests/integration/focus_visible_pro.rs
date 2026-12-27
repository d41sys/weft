//! Verifies WCAG 2.2 SC 2.4.7 (Focus Visible) across Pro & Workspace editor modules
//! (`find_bar`, `multi_select`, `inspector`, `tab_group`, `inline_edit`, and `color_input`):
//! - Every interactive `pressable` control keeps a non-transparent `focus_ring` painted
//!   around its bounds on keyboard focus (and paints none at rest).
//! - Wrapped `text_field` controls whose inner ring is suppressed switch their enclosing
//!   container border to `c.accent` when focused (and revert when blurred).

use weft::{Builtin, Cx, El, KeyEvent, Rect, Runtime, col, text};
use weft_gfx::Cmd;
use weft_kit::{
    ColorInput, ColorInputModel, FindBar, FindBarModel, GroupedTab, Hsv, InlineEdit,
    InlineEditModel, Inspector, InspectorRow, InspectorSection, MultiSelect, MultiSelectLabels,
    MultiSelectModel, MultiSelectOption, TabGroupSpec, TabGroups, Tone,
};

fn rect_encloses(outer: Rect, inner: Rect) -> bool {
    const EPS: f32 = 1.0;
    outer.x <= inner.x + EPS
        && outer.y <= inner.y + EPS
        && outer.x + outer.w >= inner.x + inner.w - EPS
        && outer.y + outer.h >= inner.y + inner.h - EPS
}

fn assert_focus_ring_visible<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let ring = rt.theme().colors.focus_ring;
    assert!(ring.a > 0.0, "theme focus_ring must be visible");

    rt.blur();
    let rest_rings = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == ring))
        .count();
    assert_eq!(rest_rings, 0, "{key}: no focus ring should paint at rest");

    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: control must accept focus");
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some(key),
        "{key}: control must hold focus"
    );
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let focused_rings = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                Cmd::Border { rect, colors, .. }
                    if colors.top == ring && rect_encloses(*rect, target)
            )
        })
        .count();
    assert_eq!(
        focused_rings, 1,
        "{key}: expected 1 visible focus ring around focused control bounds {target:?}"
    );
}

fn assert_wrapped_input_focus_border<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let accent = rt.theme().colors.accent;
    assert!(accent.a > 0.0, "theme accent must be visible");

    rt.blur();
    rt.frame();
    rt.advance(0.5);
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let rest_accent = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                Cmd::Border { rect, colors, .. }
                    if colors.top == accent && rect_encloses(*rect, target)
            )
        })
        .count();

    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: text_field must accept focus");
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some(key),
        "{key}: text_field must hold focus"
    );
    rt.frame();
    rt.advance(0.5);
    let focused_accent = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| {
            matches!(
                c,
                Cmd::Border { rect, colors, .. }
                    if colors.top == accent && rect_encloses(*rect, target)
            )
        })
        .count();
    assert_eq!(
        focused_accent,
        rest_accent + 1,
        "{key}: expected outer input container to switch its border to accent when focused"
    );
}

/// A search inside a panel draws no frame of its own: focused, it shows its caret and no
/// border comes round it.
fn assert_frameless_search_focus<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    rt.blur();
    rt.frame();
    rt.advance(0.5);
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let drawn = |rt: &mut Runtime<S>| {
        let (mut borders, mut carets) = (0, 0);
        for cmd in &rt.frame().cmds {
            match cmd {
                Cmd::Border { rect, colors, .. }
                    if colors.top.a > 0.0 && rect_encloses(*rect, target) =>
                {
                    borders += 1;
                }
                Cmd::Rect { rect, .. } if rect.w <= 2.0 && rect_encloses(target, *rect) => {
                    carets += 1;
                }
                _ => {}
            }
        }
        (borders, carets)
    };
    let (borders, carets) = drawn(rt);
    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: the search must accept focus");
    assert_eq!(
        drawn(rt),
        (borders, carets + 1),
        "{key}: a caret, no border"
    );
}

fn assert_settles_to_idle<S: 'static>(rt: &mut Runtime<S>) {
    rt.blur();
    for _ in 0..90 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(!rt.is_moving(), "controls must settle to 0 Hz idle state");
}

#[test]
fn find_bar_controls_show_visible_focus_indicators() {
    struct State {
        model: FindBarModel,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        let t = cx.theme();
        col().fill(t.colors.page).w_full().pad(12.0).child(
            FindBar::new("fb", &s.model)
                .total_matches(3)
                .bind(|s: &mut State| &mut s.model)
                .on_replace(|_, _| {})
                .on_replace_all(|_, _| {})
                .on_close(|_, _| {})
                .build(cx),
        )
    }

    let mut model = FindBarModel::with_query("weft");
    model.show_replace = true;
    let mut rt = Runtime::new(State { model }, view, (720.0, 240.0), 2.0, false);
    rt.frame();

    for key in [
        "fb:toggle-rep",
        "fb:case",
        "fb:word",
        "fb:regex",
        "fb:prev",
        "fb:next",
        "fb:close",
        "fb:rep-one",
        "fb:rep-all",
    ] {
        assert_focus_ring_visible(&mut rt, key);
    }
    for key in ["fb:find", "fb:replace"] {
        assert_wrapped_input_focus_border(&mut rt, key);
    }
    assert_settles_to_idle(&mut rt);
}

#[test]
fn multi_select_controls_show_visible_focus_indicators() {
    struct State {
        model: MultiSelectModel,
        selected: Vec<String>,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        let t = cx.theme();
        col().fill(t.colors.page).w_full().pad(12.0).child(
            MultiSelect::new(
                "ms",
                MultiSelectLabels {
                    name: "Tags".into(),
                    ..MultiSelectLabels::default()
                },
                [
                    MultiSelectOption::new("rust", "Rust").icon(Builtin::Wrench),
                    MultiSelectOption::new("metal", "Metal"),
                    MultiSelectOption::new("wgpu", "wgpu"),
                ],
                s.selected.clone(),
            )
            .bind(&s.model, |s: &mut State| &mut s.model)
            .on_change(|s: &mut State, _, next| s.selected = next)
            .build(cx),
        )
    }

    let mut rt = Runtime::new(
        State {
            model: MultiSelectModel::new(),
            selected: vec!["rust".to_string()],
        },
        view,
        (480.0, 420.0),
        2.0,
        false,
    );
    rt.frame();

    assert_focus_ring_visible(&mut rt, "ms:trigger");

    rt.update(|s, _| s.model.open());
    rt.frame();
    rt.advance(0.5);
    rt.frame();

    // The popup's search draws no frame of its own: its caret says it has the focus.
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("ms:search"));
    // The options are walked from the filter, which keeps the focus.
    assert!(!rt.focus("ms:opt:rust"));
    assert_focus_ring_visible(&mut rt, "ms:clear");
    assert_settles_to_idle(&mut rt);
}

#[test]
fn inspector_controls_show_visible_focus_indicators() {
    struct State {
        filter: String,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        let t = cx.theme();
        col().fill(t.colors.page).w_full().pad(12.0).child(
            Inspector::new("insp", "Material", &s.filter)
                .section(InspectorSection::new(
                    "shade",
                    "Shading",
                    true,
                    [InspectorRow::new("Roughness", text("0.42")).resettable(true, |_, _| {})],
                ))
                .on_filter(|s: &mut State, _, q| s.filter = q)
                .on_toggle_section(|_, _, _| {})
                .on_reset_all(|_, _| {})
                .build(cx),
        )
    }

    let mut rt = Runtime::new(
        State {
            filter: String::new(),
        },
        view,
        (420.0, 320.0),
        2.0,
        false,
    );
    rt.frame();

    for key in ["insp:reset-all", "insp:sec:shade", "insp:rst:shade:0"] {
        assert_focus_ring_visible(&mut rt, key);
    }
    assert_frameless_search_focus(&mut rt, "insp:filter");
    assert_settles_to_idle(&mut rt);
}

#[test]
fn tab_group_controls_show_visible_focus_indicators() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let t = cx.theme();
        col().fill(t.colors.page).w_full().pad(12.0).child(
            TabGroups::new(
                "tg",
                [TabGroupSpec::new("core", "Core", Tone::Accent, false)],
                [
                    GroupedTab::new("a", "paint.rs").group("core"),
                    GroupedTab::new("b", "README.md"),
                ],
                "a",
            )
            .on_select(|_, _, _| {})
            .on_toggle_group(|_, _, _| {})
            .on_close(|_, _, _| {})
            .build(cx),
        )
    }

    let mut rt = Runtime::new((), view, (640.0, 160.0), 2.0, false);
    rt.frame();

    for key in ["tg:grp:core", "tg:t:a", "tg:x:a", "tg:t:b", "tg:x:b"] {
        assert_focus_ring_visible(&mut rt, key);
    }
    assert_settles_to_idle(&mut rt);
}

#[test]
fn inline_edit_controls_show_visible_focus_indicators() {
    struct State {
        title: String,
        model: InlineEditModel,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        let t = cx.theme();
        col().fill(t.colors.page).w_full().pad(12.0).child(
            InlineEdit::new("ie", "Title", &s.title, &s.model, |s: &mut State| {
                &mut s.model
            })
            .on_commit(|s, _, next| s.title = next)
            .build(cx),
        )
    }

    let mut rt = Runtime::new(
        State {
            title: "Weft Engine".to_string(),
            model: InlineEditModel::new(),
        },
        view,
        (480.0, 160.0),
        2.0,
        false,
    );
    rt.frame();

    assert_focus_ring_visible(&mut rt, "ie");

    rt.update(|s, _| s.model.begin("Weft Engine"));
    rt.frame();

    assert_wrapped_input_focus_border(&mut rt, "ie:input");
    for key in ["ie:confirm", "ie:cancel"] {
        assert_focus_ring_visible(&mut rt, key);
    }
    assert_settles_to_idle(&mut rt);
}

#[test]
fn color_input_controls_show_visible_focus_indicators() {
    struct State {
        value: Hsv,
        model: ColorInputModel,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        let t = cx.theme();
        col().fill(t.colors.page).w_full().pad(12.0).child(
            ColorInput::new("ci", "Accent", s.value)
                .bind(&s.model, |s: &mut State| &mut s.model)
                .on_change(|s: &mut State, _, next| s.value = next)
                .build(cx),
        )
    }

    let mut rt = Runtime::new(
        State {
            value: Hsv::new(217.0, 0.76, 0.96, 1.0),
            model: ColorInputModel::new(),
        },
        view,
        (420.0, 200.0),
        2.0,
        false,
    );
    rt.frame();

    for key in ["ci:swatch", "ci:fmt"] {
        assert_focus_ring_visible(&mut rt, key);
    }
    assert_wrapped_input_focus_border(&mut rt, "ci:input");
    assert_settles_to_idle(&mut rt);
}
