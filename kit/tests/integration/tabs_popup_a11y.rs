//! WAI-ARIA APG accessibility tests for `Tabs`, `PopupList`, and `TeachingBubble` (Issue #253).

use crate::common;

use common::{focused, has, key, list, node};
use serde_json::Value;
use weft::{Cx, El, KeyEvent, Mods, Role, Runtime, col, el, text};
use weft_kit::{PopupItem, PopupList, TabItem, Tabs, TeachingBubble};

fn find_role(n: &Value, role: &str) -> Option<Value> {
    if n["role"] == role {
        return Some(n.clone());
    }
    n["children"]
        .as_array()?
        .iter()
        .find_map(|c| find_role(c, role))
}

fn chord<S: 'static>(rt: &mut Runtime<S>, name: &str, mods: Mods) -> bool {
    rt.key_down(&KeyEvent {
        key: name.into(),
        mods,
        repeat: false,
    })
}

// ---- Tabs ----

struct TabsUi {
    tab: usize,
    with_panel: bool,
    reorder: bool,
}

fn tabs_view(s: &TabsUi, cx: &Cx) -> El<TabsUi> {
    let items = [
        TabItem::new("Overview").id("t0"),
        TabItem::new("Blocked").id("t1").disabled(true),
        TabItem::new("Settings").id("t2"),
    ];
    let mut strip = Tabs::new("tabs", "Workspace sections", items)
        .selected(s.tab)
        .on_select(|st: &mut TabsUi, _, i| st.tab = i);
    if s.reorder {
        strip = strip.on_move(|_: &mut TabsUi, _, _| {});
    }
    let mut root = col().key("root").w(500.0).gap(8.0).child(strip.build(cx));
    if s.with_panel {
        let open_name = ["Overview", "Blocked", "Settings"][s.tab];
        root = root.child(Tabs::panel(
            "tabs",
            open_name,
            text("Panel body").key("body"),
        ));
    }
    root
}

#[test]
fn tabs_selected_tab_controls_tab_panel_and_tracks_selection() {
    let mut rt = Runtime::new(
        TabsUi {
            tab: 0,
            with_panel: true,
            reorder: false,
        },
        tabs_view,
        (600.0, 400.0),
        1.0,
        false,
    );
    rt.advance(1.0);

    let t0 = node(&mut rt, "tabs:t0");
    assert_eq!(t0["role"], "tab");
    assert!(has(&t0, "selected"));
    assert_eq!(list(&t0, "controls"), vec!["tabs:panel"]);
    assert!(list(&node(&mut rt, "tabs:t1"), "controls").is_empty());
    assert!(list(&node(&mut rt, "tabs:t2"), "controls").is_empty());

    // Modifier chords must not switch tabs.
    assert!(rt.focus("tabs:t0"));
    assert!(!chord(
        &mut rt,
        "ArrowRight",
        Mods {
            ctrl: true,
            ..Mods::default()
        }
    ));
    assert!(!chord(
        &mut rt,
        "ArrowRight",
        Mods {
            alt: true,
            ..Mods::default()
        }
    ));
    assert!(!chord(
        &mut rt,
        "ArrowRight",
        Mods {
            cmd: true,
            ..Mods::default()
        }
    ));
    assert_eq!(rt.state().tab, 0);

    // ArrowRight skips disabled tab and moves controls relation to the newly selected tab.
    assert!(key(&mut rt, "ArrowRight"));
    rt.advance(0.0);
    assert_eq!(rt.state().tab, 2);
    assert_eq!(focused(&rt), "tabs:t2");
    assert_eq!(
        list(&node(&mut rt, "tabs:t2"), "controls"),
        vec!["tabs:panel"]
    );
    assert!(list(&node(&mut rt, "tabs:t0"), "controls").is_empty());

    // Home and End jump to first and last enabled tabs.
    assert!(key(&mut rt, "Home"));
    rt.advance(0.0);
    assert_eq!(rt.state().tab, 0);
    assert_eq!(
        list(&node(&mut rt, "tabs:t0"), "controls"),
        vec!["tabs:panel"]
    );

    assert!(key(&mut rt, "End"));
    rt.advance(0.0);
    assert_eq!(rt.state().tab, 2);
    assert_eq!(
        list(&node(&mut rt, "tabs:t2"), "controls"),
        vec!["tabs:panel"]
    );
}

#[test]
fn tabs_without_panel_safely_omits_controls_relation() {
    let mut rt = Runtime::new(
        TabsUi {
            tab: 0,
            with_panel: false,
            reorder: false,
        },
        tabs_view,
        (600.0, 400.0),
        1.0,
        false,
    );
    rt.advance(1.0);

    let t0 = node(&mut rt, "tabs:t0");
    assert_eq!(t0["role"], "tab");
    assert!(has(&t0, "selected"));
    assert!(list(&t0, "controls").is_empty());
}

#[test]
fn reorderable_tabs_wire_controls_on_selected_tab() {
    let mut rt = Runtime::new(
        TabsUi {
            tab: 2,
            with_panel: true,
            reorder: true,
        },
        tabs_view,
        (600.0, 400.0),
        1.0,
        false,
    );
    rt.advance(1.0);

    assert_eq!(
        list(&node(&mut rt, "tabs:t2"), "controls"),
        vec!["tabs:panel"]
    );
    assert!(list(&node(&mut rt, "tabs:t0"), "controls").is_empty());
}

// ---- PopupList ----

struct PopupUi {
    open: bool,
    items: Vec<PopupItem>,
    active: Option<usize>,
    chosen: Option<String>,
    dismissed: usize,
}

fn popup_view(s: &PopupUi, cx: &Cx) -> El<PopupUi> {
    let mut root = col().key("root").w(500.0).h(500.0).pad(20.0).child(
        el().key("trigger")
            .role(Role::Button)
            .label("Open commands")
            .focusable()
            .size(120.0, 32.0)
            .on_press(|st: &mut PopupUi| st.open = true),
    );
    if s.open {
        root = root.child(
            PopupList::new("pop", "trigger", "Commands", s.items.clone())
                .active(s.active)
                .on_choose(|st: &mut PopupUi, _, id| {
                    st.chosen = Some(id);
                    st.open = false;
                })
                .on_dismiss(|st: &mut PopupUi| {
                    st.dismissed += 1;
                    st.open = false;
                })
                .build(cx),
        );
    }
    root
}

#[test]
fn popup_list_keys_go_on_from_the_row_the_pointer_is_on() {
    let mut rt = Runtime::new(
        PopupUi {
            open: true,
            items: sample_popup_items(),
            active: Some(0),
            chosen: None,
            dismissed: 0,
        },
        popup_view,
        (500.0, 500.0),
        1.0,
        true,
    );
    rt.frame();
    let row = rt.rect_of("pop:gamma").unwrap();
    rt.pointer_move(row.x + 20.0, row.y + row.h / 2.0);
    rt.frame();
    assert_eq!(focused(&rt), "pop:gamma");
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "pop:delta");
}

fn sample_popup_items() -> Vec<PopupItem> {
    vec![
        PopupItem::new("alpha", "Alpha"),
        PopupItem::new("beta", "Beta").disabled(true),
        PopupItem::new("gamma", "Gamma"),
        PopupItem::new("delta", "Delta"),
    ]
}

#[test]
fn popup_list_exposes_listbox_and_option_roles_and_focuses_active_item() {
    let mut rt = Runtime::new(
        PopupUi {
            open: false,
            items: sample_popup_items(),
            active: Some(2),
            chosen: None,
            dismissed: 0,
        },
        popup_view,
        (600.0, 600.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    assert!(rt.focus("trigger"));
    assert!(rt.press_key("trigger"));
    rt.advance(1.0);

    assert_eq!(focused(&rt), "pop:gamma");

    let pop = node(&mut rt, "pop");
    let lb = find_role(&pop, "list-box").expect("PopupList must expose Role::ListBox");
    assert_eq!(lb["name"], "Commands");

    let alpha = node(&mut rt, "pop:alpha");
    let beta = node(&mut rt, "pop:beta");
    let gamma = node(&mut rt, "pop:gamma");
    assert_eq!(alpha["role"], "list-box-option");
    assert_eq!(beta["role"], "list-box-option");
    assert_eq!(gamma["role"], "list-box-option");
    assert!(has(&beta, "disabled"));
    assert!(has(&gamma, "selected"));
    assert!(!has(&alpha, "selected"));
}

#[test]
fn popup_list_initial_focus_skips_disabled_active_and_handles_none_or_empty() {
    // Active points to a disabled item -> falls back to first enabled item.
    let mut rt = Runtime::new(
        PopupUi {
            open: false,
            items: vec![
                PopupItem::new("first", "First").disabled(true),
                PopupItem::new("second", "Second"),
                PopupItem::new("third", "Third"),
            ],
            active: Some(0),
            chosen: None,
            dismissed: 0,
        },
        popup_view,
        (600.0, 600.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    assert!(rt.press_key("trigger"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "pop:second");

    // Active is None -> falls back to first enabled item.
    rt.update(|s, _| {
        s.open = false;
        s.active = None;
    });
    rt.advance(1.0);
    assert!(rt.press_key("trigger"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "pop:second");

    // Empty list -> opens cleanly with listbox role and no crash.
    rt.update(|s, _| {
        s.open = false;
        s.items.clear();
    });
    rt.advance(1.0);
    assert!(rt.press_key("trigger"));
    rt.advance(1.0);
    let pop = node(&mut rt, "pop");
    assert!(find_role(&pop, "list-box").is_some());
}

#[test]
fn popup_list_navigates_with_arrows_home_end_typeahead_and_chooses_or_dismisses() {
    let mut rt = Runtime::new(
        PopupUi {
            open: false,
            items: sample_popup_items(),
            active: Some(0),
            chosen: None,
            dismissed: 0,
        },
        popup_view,
        (600.0, 600.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    assert!(rt.focus("trigger"));
    assert!(rt.press_key("trigger"));
    rt.advance(1.0);
    assert_eq!(focused(&rt), "pop:alpha");

    // ArrowDown skips disabled "beta".
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "pop:gamma");

    // ArrowDown moves to "delta" and wraps back to "alpha".
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "pop:delta");
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "pop:alpha");

    // ArrowUp wraps to "delta".
    assert!(key(&mut rt, "ArrowUp"));
    assert_eq!(focused(&rt), "pop:delta");

    // Home / End jump to first / last enabled options.
    assert!(key(&mut rt, "Home"));
    assert_eq!(focused(&rt), "pop:alpha");
    assert!(key(&mut rt, "End"));
    assert_eq!(focused(&rt), "pop:delta");

    // Type-ahead jumps to matching option ("g" -> Gamma).
    assert!(key(&mut rt, "g"));
    assert_eq!(focused(&rt), "pop:gamma");

    // Enter activates focused option.
    assert!(key(&mut rt, "Enter"));
    rt.advance(1.0);
    assert_eq!(rt.state().chosen.as_deref(), Some("gamma"));
    assert!(!rt.state().open);

    // Reopen and press Escape to dismiss.
    assert!(rt.press_key("trigger"));
    rt.advance(1.0);
    assert!(rt.state().open);
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert!(!rt.state().open);
    assert_eq!(rt.state().dismissed, 1);
}

// ---- TeachingBubble ----

struct BubbleUi {
    with_dismiss: bool,
    dismissed: usize,
    next_clicks: usize,
}

fn bubble_view(s: &BubbleUi, cx: &Cx) -> El<BubbleUi> {
    let mut tb = TeachingBubble::new(
        "tour",
        "Quick tips",
        "Press Esc anytime to dismiss this tip.",
    )
    .step(1, 3)
    .on_next(|st: &mut BubbleUi, _| st.next_clicks += 1)
    .on_back(|_: &mut BubbleUi, _| {});
    if s.with_dismiss {
        tb = tb.on_dismiss(|st: &mut BubbleUi, _| st.dismissed += 1);
    }
    col().key("root").w(420.0).pad(16.0).child(tb.build(cx))
}

#[test]
fn teaching_bubble_exposes_region_description_and_dismisses_on_plain_escape() {
    let mut rt = Runtime::new(
        BubbleUi {
            with_dismiss: true,
            dismissed: 0,
            next_clicks: 0,
        },
        bubble_view,
        (500.0, 400.0),
        1.0,
        false,
    );
    rt.advance(1.0);

    let region = node(&mut rt, "tour");
    assert_eq!(region["role"], "region");
    assert_eq!(region["name"], "Quick tips");
    assert_eq!(
        region["description"],
        "Press Esc anytime to dismiss this tip."
    );

    assert!(rt.focus("tour:next"));

    // Modified Escape chords must not dismiss.
    for mods in [
        Mods {
            ctrl: true,
            ..Mods::default()
        },
        Mods {
            alt: true,
            ..Mods::default()
        },
        Mods {
            cmd: true,
            ..Mods::default()
        },
        Mods {
            shift: true,
            ..Mods::default()
        },
    ] {
        assert!(!chord(&mut rt, "Escape", mods));
    }
    assert_eq!(rt.state().dismissed, 0);

    // Plain Escape invokes on_dismiss.
    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().dismissed, 1);
}

#[test]
fn teaching_bubble_without_on_dismiss_does_not_swallow_escape() {
    let mut rt = Runtime::new(
        BubbleUi {
            with_dismiss: false,
            dismissed: 0,
            next_clicks: 0,
        },
        bubble_view,
        (500.0, 400.0),
        1.0,
        false,
    );
    rt.advance(1.0);

    assert!(rt.focus("tour:next"));
    assert!(!key(&mut rt, "Escape"));
    assert_eq!(rt.state().dismissed, 0);
}
