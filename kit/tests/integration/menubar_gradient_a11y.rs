//! WCAG 2.1.1 / 2.4.7 & WAI-ARIA APG parity tests for [`Menubar`], [`GradientEditor`],
//! [`HotkeySheet`], and [`CodeEditor`].

use crate::common;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::{focused, has, key, node, rect};
use weft::{Color, Cx, El, KeyEvent, Rect, Runtime, col};
use weft_gfx::Cmd;
use weft_kit::{
    CodeEditor, GradientEditor, GradientStop, HotkeyBinding, HotkeyGroup, HotkeySheet, MenuOption,
    Menubar, MenubarMenu, MenubarModel,
};

struct Ui {
    menubar: MenubarModel,
    invoked: Vec<&'static str>,
    stops: Vec<GradientStop>,
    selected_stop: usize,
    query: String,
    code: String,
}

impl Ui {
    fn new() -> Self {
        Self {
            menubar: MenubarModel::new(),
            invoked: Vec::new(),
            stops: vec![
                GradientStop::new(0.0, Color::rgba8(59, 130, 246, 255)),
                GradientStop::new(0.5, Color::rgba8(20, 184, 166, 255)),
                GradientStop::new(1.0, Color::rgba8(16, 185, 129, 255)),
            ],
            selected_stop: 0,
            query: String::new(),
            code: "fn main() {\n    println!(\"hi\");\n}".to_string(),
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let menus = vec![
        MenubarMenu::new(
            "File",
            vec![
                MenuOption::new("New").on_press(|s: &mut Ui, _| s.invoked.push("new")),
                MenuOption::new("Open").on_press(|s: &mut Ui, _| s.invoked.push("open")),
            ],
        ),
        MenubarMenu::new(
            "Edit",
            vec![
                MenuOption::new("Undo").on_press(|s: &mut Ui, _| s.invoked.push("undo")),
                MenuOption::new("Redo").on_press(|s: &mut Ui, _| s.invoked.push("redo")),
            ],
        ),
        MenubarMenu::new(
            "View",
            vec![MenuOption::new("Zoom In").on_press(|s: &mut Ui, _| s.invoked.push("zoom"))],
        ),
    ];

    let groups = vec![HotkeyGroup::new(
        "Navigation",
        [
            HotkeyBinding::new("Command palette", ["⌘", "K"]),
            HotkeyBinding::new("Quick open", ["⌘", "P"]),
        ],
    )];

    col()
        .key("root")
        .w(520.0)
        .gap(16.0)
        .pad(12.0)
        .child(
            Menubar::new("mb", menus)
                .bind(&s.menubar, |s: &mut Ui| &mut s.menubar)
                .build(cx),
        )
        .child(
            GradientEditor::new("grad", s.stops.clone())
                .selected(s.selected_stop)
                .on_select(|s: &mut Ui, _, idx| s.selected_stop = idx)
                .on_change(|s: &mut Ui, _, next| s.stops = next)
                .build(cx),
        )
        .child(
            HotkeySheet::new("hk", s.query.clone(), groups)
                .on_filter(|s: &mut Ui, _, q| s.query = q)
                .build(cx),
        )
        .child(
            CodeEditor::new("ed", "Main source", s.code.clone())
                .language("rust")
                .on_change(|s: &mut Ui, _, src| s.code = src)
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (560.0, 960.0), 1.0, false);
    rt.advance(0.0);
    rt
}

fn borders(rt: &mut Runtime<Ui>) -> Vec<(Rect, Color)> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Cmd::Border { rect, colors, .. } => Some((*rect, colors.top)),
            _ => None,
        })
        .collect()
}

fn rect_close(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 1.0
        && (a.y - b.y).abs() < 1.0
        && (a.w - b.w).abs() < 1.0
        && (a.h - b.h).abs() < 1.0
}

fn a11y_adjust(
    rt: &mut Runtime<Ui>,
    target_key: &str,
    action: Action,
    data: Option<ActionData>,
) -> bool {
    let id = NodeId(node(rt, target_key)["id"].as_u64().unwrap());
    rt.a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: id,
        data,
    })
}

// ---- Menubar ----

#[test]
fn menubar_trigger_emits_theme_focus_ring_on_keyboard_focus() {
    let mut rt = runtime();
    let expected_ring = rt.theme().colors.focus_ring;
    assert!(expected_ring.a > 0.0, "theme focus ring must be visible");

    // Tab onto the first menubar trigger so focus_visible is active.
    key(&mut rt, "Tab");
    assert_eq!(focused(&rt), "mb:m:0");

    let trig_rect = rect(&mut rt, "mb:m:0");
    let expected_outer = Rect::new(
        trig_rect.x - 4.0,
        trig_rect.y - 4.0,
        trig_rect.w + 8.0,
        trig_rect.h + 8.0,
    );
    let ring_borders: Vec<Color> = borders(&mut rt)
        .into_iter()
        .filter(|(r, _)| rect_close(*r, expected_outer))
        .map(|(_, c)| c)
        .collect();
    assert!(
        ring_borders.contains(&expected_ring),
        "expected WCAG 2.4.7 focus ring {expected_ring:?} around mb:m:0, got {ring_borders:?}"
    );
}

#[test]
fn menubar_closed_arrow_home_end_navigation_and_modifier_guard() {
    let mut rt = runtime();
    assert!(rt.focus("mb:m:0"));
    assert_eq!(rt.state().menubar.open_index(), None);

    // Right wraps across all triggers without opening any menu.
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "mb:m:1");
    assert_eq!(rt.state().menubar.open_index(), None);

    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "mb:m:2");
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "mb:m:0");

    // Left wraps backwards without opening any menu.
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "mb:m:2");
    assert_eq!(rt.state().menubar.open_index(), None);

    // Home / End jump to first and last trigger.
    assert!(key(&mut rt, "Home"));
    assert_eq!(focused(&rt), "mb:m:0");
    assert!(key(&mut rt, "End"));
    assert_eq!(focused(&rt), "mb:m:2");
    assert_eq!(rt.state().menubar.open_index(), None);

    // Modifier chords must not be consumed.
    assert!(!rt.key_down(&KeyEvent::new("ArrowRight").ctrl()));
    assert!(!rt.key_down(&KeyEvent::new("ArrowLeft").alt()));
    assert!(!rt.key_down(&KeyEvent::new("ArrowDown").cmd()));
    assert!(!rt.key_down(&KeyEvent::new("Home").ctrl()));
    assert!(!rt.key_down(&KeyEvent::new("End").cmd()));
    assert_eq!(focused(&rt), "mb:m:2");
    assert_eq!(rt.state().menubar.open_index(), None);
}

#[test]
fn menubar_arrow_down_opens_and_horizontal_keys_switch_open_menu_and_escape_closes() {
    let mut rt = runtime();
    assert!(rt.focus("mb:m:1"));

    // ArrowDown opens the currently focused menu.
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().menubar.open_index(), Some(1));
    assert!(has(&node(&mut rt, "mb:m:1"), "expanded"));
    assert!(rt.rect_of("mb:list:1").is_some());

    // ArrowRight switches to the next open menu and updates trigger focus.
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    assert_eq!(rt.state().menubar.open_index(), Some(2));
    assert!(rt.rect_of("mb:list:2").is_some());

    // ArrowLeft switches back.
    assert!(key(&mut rt, "ArrowLeft"));
    rt.frame();
    assert_eq!(rt.state().menubar.open_index(), Some(1));

    // Home / End while focused on a trigger with an open menu switch the open menu too.
    assert!(rt.focus("mb:m:1"));
    assert!(key(&mut rt, "Home"));
    rt.frame();
    assert_eq!(rt.state().menubar.open_index(), Some(0));
    assert!(rt.focus("mb:m:0"));
    assert!(key(&mut rt, "End"));
    rt.frame();
    assert_eq!(rt.state().menubar.open_index(), Some(2));

    // Escape closes the open menu (advance past popover_exit animation).
    assert!(key(&mut rt, "Escape"));
    rt.advance(0.5);
    assert_eq!(rt.state().menubar.open_index(), None);
    assert!(rt.rect_of("mb:list:2").is_none());
}

#[test]
fn menubar_arrows_go_the_way_the_bar_reads() {
    let mut rt = runtime();
    rt.set_direction(weft::Direction::Rtl);
    rt.frame();
    assert!(rt.focus("mb:m:0"));
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "mb:m:1");
    assert!(key(&mut rt, "ArrowDown"));
    rt.advance(0.5);
    rt.frame();

    // From inside the open menu too.
    assert!(focused(&rt).starts_with("mb:list:1"), "{}", focused(&rt));
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    assert_eq!(rt.state().menubar.open_index(), Some(0));
}

// ---- GradientEditor ----

#[test]
fn gradient_stop_pins_expose_slider_role_range_and_value_text() {
    let mut rt = runtime();
    let s0 = node(&mut rt, "grad:stop:0");
    let s1 = node(&mut rt, "grad:stop:1");
    let s2 = node(&mut rt, "grad:stop:2");

    assert_eq!(s0["role"], "slider");
    assert_eq!(s0["name"], "Stop 1 position");
    assert_eq!(s0["min"].as_f64(), Some(0.0));
    assert_eq!(s0["max"].as_f64(), Some(1.0));
    assert_eq!(s0["step"].as_f64(), Some(0.05));
    assert_eq!(s0["now"].as_f64(), Some(0.0));
    assert_eq!(s0["value"], "0%");

    assert_eq!(s1["role"], "slider");
    assert_eq!(s1["name"], "Stop 2 position");
    assert_eq!(s1["now"].as_f64(), Some(0.5));
    assert_eq!(s1["value"], "50%");

    assert_eq!(s2["role"], "slider");
    assert_eq!(s2["name"], "Stop 3 position");
    assert_eq!(s2["now"].as_f64(), Some(1.0));
    assert_eq!(s2["value"], "100%");
}

#[test]
fn gradient_stop_keyboard_steps_fine_shift_home_end_clamps_and_selects() {
    let mut rt = runtime();
    assert_eq!(rt.state().selected_stop, 0);

    // Focus stop 1 (initially at 0.50, not selected).
    assert!(rt.focus("grad:stop:1"));

    // Coarse step (+0.05) selects stop 1 and moves it to 0.55.
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().selected_stop, 1);
    assert!((rt.state().stops[1].pos - 0.55).abs() < 1e-5);

    // ArrowUp also steps +0.05 -> 0.60.
    assert!(key(&mut rt, "ArrowUp"));
    assert!((rt.state().stops[1].pos - 0.60).abs() < 1e-5);

    // ArrowLeft and ArrowDown step -0.05 -> 0.50.
    assert!(key(&mut rt, "ArrowLeft"));
    assert!(key(&mut rt, "ArrowDown"));
    assert!((rt.state().stops[1].pos - 0.50).abs() < 1e-5);

    // Shift+ArrowRight / Shift+ArrowLeft perform fine 0.01 steps.
    assert!(rt.key_down(&KeyEvent::new("ArrowRight").shift()));
    assert!((rt.state().stops[1].pos - 0.51).abs() < 1e-5);
    assert!(rt.key_down(&KeyEvent::new("ArrowLeft").shift()));
    assert!((rt.state().stops[1].pos - 0.50).abs() < 1e-5);

    // Home -> 0.0, clamped on further ArrowLeft.
    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().stops[1].pos, 0.0);
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(rt.state().stops[1].pos, 0.0);

    // End -> 1.0, clamped on further ArrowRight.
    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().stops[1].pos, 1.0);
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().stops[1].pos, 1.0);

    // Modifier chords are ignored.
    assert!(!rt.key_down(&KeyEvent::new("ArrowLeft").ctrl()));
    assert!(!rt.key_down(&KeyEvent::new("Home").alt()));
    assert!(!rt.key_down(&KeyEvent::new("ArrowDown").cmd()));
    assert_eq!(rt.state().stops[1].pos, 1.0);

    // Click-to-select still selects stop 2.
    assert!(rt.press_key("grad:stop:2"));
    assert_eq!(rt.state().selected_stop, 2);
}

#[test]
fn gradient_stop_a11y_adjust_clamps_and_ignores_non_finite() {
    let mut rt = runtime();

    assert!(a11y_adjust(&mut rt, "grad:stop:1", Action::Increment, None));
    assert!((rt.state().stops[1].pos - 0.55).abs() < 1e-5);

    assert!(a11y_adjust(&mut rt, "grad:stop:1", Action::Decrement, None));
    assert!((rt.state().stops[1].pos - 0.50).abs() < 1e-5);

    assert!(a11y_adjust(
        &mut rt,
        "grad:stop:1",
        Action::SetValue,
        Some(ActionData::NumericValue(0.35)),
    ));
    assert!((rt.state().stops[1].pos - 0.35).abs() < 1e-5);

    // Out-of-range numeric values clamp to 0.0..=1.0.
    assert!(a11y_adjust(
        &mut rt,
        "grad:stop:1",
        Action::SetValue,
        Some(ActionData::NumericValue(2.5)),
    ));
    assert_eq!(rt.state().stops[1].pos, 1.0);

    assert!(a11y_adjust(
        &mut rt,
        "grad:stop:1",
        Action::SetValue,
        Some(ActionData::NumericValue(-0.75)),
    ));
    assert_eq!(rt.state().stops[1].pos, 0.0);

    // Non-finite values are ignored.
    assert!(a11y_adjust(
        &mut rt,
        "grad:stop:1",
        Action::SetValue,
        Some(ActionData::NumericValue(0.42)),
    ));
    assert!(a11y_adjust(
        &mut rt,
        "grad:stop:1",
        Action::SetValue,
        Some(ActionData::NumericValue(f64::NAN)),
    ));
    assert!(a11y_adjust(
        &mut rt,
        "grad:stop:1",
        Action::SetValue,
        Some(ActionData::NumericValue(f64::INFINITY)),
    ));
    assert!(a11y_adjust(
        &mut rt,
        "grad:stop:1",
        Action::SetValue,
        Some(ActionData::NumericValue(f64::NEG_INFINITY)),
    ));
    assert!((rt.state().stops[1].pos - 0.42).abs() < 1e-5);
}

// ---- HotkeySheet & CodeEditor WCAG 2.4.7 enclosing focus borders ----

#[test]
fn hotkey_sheet_search_bar_highlights_accent_border_on_focus() {
    let mut rt = runtime();
    let accent = rt.theme().colors.accent;
    let field_rect = rect(&mut rt, "hk:search");

    let search_bar_border = |rt: &mut Runtime<Ui>| -> Option<Color> {
        borders(rt).into_iter().find_map(|(r, c)| {
            // The enclosing search bar contains the search field vertically and horizontally.
            if r.x <= field_rect.x
                && r.y <= field_rect.y
                && r.right() >= field_rect.right()
                && r.bottom() >= field_rect.bottom()
                && (r.h - 32.0).abs() < 1.0
            {
                Some(c)
            } else {
                None
            }
        })
    };

    let resting = search_bar_border(&mut rt);
    assert!(
        resting.is_some_and(|c| c != accent),
        "resting search bar should use a neutral control border, got {resting:?}"
    );

    // The ring is for the keyboard (`Cx::focus_visible`): the focus comes by a key.
    key(&mut rt, "Tab");
    assert!(rt.focus("hk:search"));
    rt.advance(0.5);
    assert_eq!(
        search_bar_border(&mut rt),
        Some(accent),
        "focused HotkeySheet search bar must highlight with c.accent border (WCAG 2.4.7)"
    );
}

#[test]
fn code_editor_frame_highlights_accent_border_on_input_focus() {
    let mut rt = runtime();
    let accent = rt.theme().colors.accent;
    let line = rt.theme().colors.line;
    let frame_rect = rect(&mut rt, "ed");

    let frame_border = |rt: &mut Runtime<Ui>| -> Option<Color> {
        borders(rt)
            .into_iter()
            .find(|(r, _)| rect_close(*r, frame_rect))
            .map(|(_, c)| c)
    };

    assert_eq!(
        frame_border(&mut rt),
        Some(line),
        "resting CodeEditor frame should use c.line border"
    );

    assert!(rt.focus("ed:input"));
    rt.frame();
    assert_eq!(
        frame_border(&mut rt),
        Some(accent),
        "focused CodeEditor frame must highlight with c.accent border (WCAG 2.4.7)"
    );
    assert_eq!(node(&mut rt, "ed:input")["name"], "Main source");
}

#[test]
fn a_click_on_the_line_after_a_wrap_edits_that_line_even_in_an_rtl_window() {
    let mut rt = runtime();
    rt.set_direction(weft::Direction::Rtl);
    let long = "a".repeat(120);
    rt.update(|s, _| s.code = format!("{long}\nlast"));
    let second = rect(&mut rt, "ed:line:1:code");
    let first = rect(&mut rt, "ed:line:0:code");
    let input = rect(&mut rt, "ed:input");
    assert!(
        first.h > 20.0,
        "long line did not wrap: {first:?}, {second:?}, {input:?}"
    );
    let inset = rt.theme().spacing.s3 + weft::FIELD_TEXT_INSET;
    rt.pointer_down(second.x + inset + 0.1, second.y + 4.0);
    rt.pointer_up(second.x + inset + 0.1, second.y + 4.0);
    assert!(rt.ime_preedit("に", None));
    rt.frame();
    assert_eq!(rt.state().code, format!("{long}\nlast"));
    assert!(rt.ime_commit("に"));
    assert_eq!(
        rt.state().code,
        format!("{long}\nにlast"),
        "{first:?} {second:?} {input:?}"
    );
}
