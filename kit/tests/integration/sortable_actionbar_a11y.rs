//! Behavioral keyboard and WAI-ARIA APG accessibility tests for [`SortableList`], [`ActionBar`],
//! and [`AlignmentMatrix`].

use crate::common;

use common::{alt, focused, key, node};
use weft::{Builtin, Cx, El, KeyEvent, Mods, Runtime, col, move_item};
use weft_kit::{ActionBar, ActionBarItem, AlignPos, AlignmentMatrix, SortableItem, SortableList};

struct Harness {
    order: Vec<&'static str>,
    selected: usize,
    actions_fired: Vec<&'static str>,
    cleared: usize,
    align: AlignPos,
}

impl Harness {
    fn new() -> Self {
        Self {
            order: vec!["alpha", "beta", "gamma"],
            selected: 3,
            actions_fired: Vec::new(),
            cleared: 0,
            align: AlignPos::Center,
        }
    }
}

fn view(s: &Harness, cx: &Cx) -> El<Harness> {
    let mut sortable =
        SortableList::new("sort", "Pipeline stages").on_move(|st: &mut Harness, mv| {
            move_item(&mut st.order, mv.from, mv.to);
        });
    for &id in &s.order {
        sortable = sortable.item(SortableItem::new(id, id));
    }

    let read_only = SortableList::new("ro-sort", "Read only")
        .item(SortableItem::new("a", "A"))
        .item(SortableItem::new("b", "B"))
        .item(SortableItem::new("c", "C"));

    let action_bar = ActionBar::new("ab", s.selected)
        .action(
            ActionBarItem::new("archive", "Archive")
                .icon(Builtin::Inbox)
                .on_press(|st: &mut Harness, _| st.actions_fired.push("archive")),
        )
        .action(
            ActionBarItem::new("pin", "Pin")
                .disabled(true)
                .on_press(|st: &mut Harness, _| st.actions_fired.push("pin")),
        )
        .action(
            ActionBarItem::new("delete", "Delete")
                .danger(true)
                .on_press(|st: &mut Harness, _| st.actions_fired.push("delete")),
        )
        .on_clear(|st: &mut Harness, _| st.cleared += 1)
        .build(cx);

    let matrix = AlignmentMatrix::new("align", "Frame anchor", s.align)
        .on_change(|st: &mut Harness, _, pos| st.align = pos)
        .build(cx);

    col()
        .size(640.0, 640.0)
        .gap(12.0)
        .pad(12.0)
        .child(sortable.build(cx))
        .child(read_only.build(cx))
        .child(action_bar)
        .child(matrix)
}

fn runtime() -> Runtime<Harness> {
    let mut rt = Runtime::new(Harness::new(), view, (640.0, 640.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.frame();
    rt
}

fn chord(rt: &mut Runtime<Harness>, name: &str, mods: Mods) -> bool {
    rt.key_down(&KeyEvent {
        key: name.into(),
        mods,
        repeat: false,
    })
}

// ---- SortableList ----

#[test]
fn sortable_rows_are_focusable_and_navigate_with_arrows_home_and_end() {
    let mut rt = runtime();
    assert!(
        rt.focus("sort:alpha"),
        "sortable row must be focusable via its canonical key"
    );
    assert_eq!(node(&mut rt, "sort:alpha")["role"], "list-item");

    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "sort:beta");
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "sort:gamma");
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "sort:alpha", "wraps from last to first");

    assert!(key(&mut rt, "ArrowUp"));
    assert_eq!(focused(&rt), "sort:gamma", "wraps from first to last");
    assert!(key(&mut rt, "Home"));
    assert_eq!(focused(&rt), "sort:alpha");
    assert!(key(&mut rt, "End"));
    assert_eq!(focused(&rt), "sort:gamma");

    assert_eq!(
        rt.state().order,
        vec!["alpha", "beta", "gamma"],
        "plain navigation must not reorder items"
    );
}

#[test]
fn sortable_alt_arrows_reorder_and_never_wrap_focus_at_boundaries() {
    let mut rt = runtime();
    assert!(rt.focus("sort:alpha"));

    // At idx == 0, Alt+ArrowUp must NOT fall through and wrap focus to the last item.
    assert!(alt(&mut rt, "ArrowUp"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["alpha", "beta", "gamma"]);
    assert_eq!(
        focused(&rt),
        "sort:alpha",
        "Alt+ArrowUp at top must keep focus on the top row"
    );

    // Move alpha down twice to reach the last position while retaining focus.
    assert!(alt(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["beta", "alpha", "gamma"]);
    assert_eq!(focused(&rt), "sort:alpha");

    assert!(alt(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["beta", "gamma", "alpha"]);
    assert_eq!(focused(&rt), "sort:alpha");

    // At last item, Alt+ArrowDown must NOT fall through and wrap focus to the first item.
    assert!(alt(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["beta", "gamma", "alpha"]);
    assert_eq!(
        focused(&rt),
        "sort:alpha",
        "Alt+ArrowDown at bottom must keep focus on the bottom row"
    );

    // Move back up one slot.
    assert!(alt(&mut rt, "ArrowUp"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["beta", "alpha", "gamma"]);
    assert_eq!(focused(&rt), "sort:alpha");

    // Alt+Home / Alt+End jump item to start/end without wrapping focus at boundaries.
    assert!(alt(&mut rt, "Home"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["alpha", "beta", "gamma"]);
    assert_eq!(focused(&rt), "sort:alpha");

    assert!(alt(&mut rt, "End"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["beta", "gamma", "alpha"]);
    assert_eq!(focused(&rt), "sort:alpha");

    // Child move button still activates via keyboard Enter without being swallowed by row on_key.
    assert!(rt.focus("sort:alpha:up"));
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert_eq!(rt.state().order, vec!["beta", "alpha", "gamma"]);
}

#[test]
fn sortable_ignores_modifier_chords_on_navigation_and_reorder() {
    let mut rt = runtime();
    assert!(rt.focus("sort:beta"));

    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    let cmd = Mods {
        cmd: true,
        ..Mods::default()
    };
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    let ctrl_alt = Mods {
        ctrl: true,
        alt: true,
        ..Mods::default()
    };
    let cmd_alt = Mods {
        cmd: true,
        alt: true,
        ..Mods::default()
    };
    let shift_alt = Mods {
        shift: true,
        alt: true,
        ..Mods::default()
    };

    for (k, m) in [
        ("ArrowDown", ctrl),
        ("ArrowUp", cmd),
        ("ArrowDown", shift),
        ("Home", ctrl),
        ("End", cmd),
        ("ArrowUp", ctrl_alt),
        ("ArrowDown", cmd_alt),
        ("ArrowUp", shift_alt),
    ] {
        assert!(
            !chord(&mut rt, k, m),
            "sortable must not consume chord {k} with {m:?}"
        );
    }

    assert_eq!(focused(&rt), "sort:beta");
    assert_eq!(rt.state().order, vec!["alpha", "beta", "gamma"]);
}

#[test]
fn sortable_read_only_without_on_move_still_navigates_focus() {
    let mut rt = runtime();
    assert!(rt.focus("ro-sort:a"));
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "ro-sort:b");
    assert!(key(&mut rt, "End"));
    assert_eq!(focused(&rt), "ro-sort:c");
    assert!(key(&mut rt, "Home"));
    assert_eq!(focused(&rt), "ro-sort:a");
    assert!(!alt(&mut rt, "ArrowDown"));
    assert_eq!(focused(&rt), "ro-sort:a");
}

// ---- ActionBar ----

#[test]
fn action_bar_supports_horizontal_toolbar_arrow_nav_and_home_end() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "ab")["role"], "toolbar");
    assert!(rt.focus("ab:act:archive"));

    // ArrowRight skips disabled "pin" button and reaches "delete".
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "ab:act:delete");

    // ArrowRight reaches the clear button, then wraps to the first action.
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "ab:clear");
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(focused(&rt), "ab:act:archive");

    // ArrowLeft wraps backwards.
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(focused(&rt), "ab:clear");

    // Home / End jump to first and last enabled controls.
    assert!(key(&mut rt, "Home"));
    assert_eq!(focused(&rt), "ab:act:archive");
    assert!(key(&mut rt, "End"));
    assert_eq!(focused(&rt), "ab:clear");

    // Modifier chords do not hijack horizontal arrow navigation.
    let cmd = Mods {
        cmd: true,
        ..Mods::default()
    };
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    assert!(!chord(&mut rt, "ArrowLeft", cmd));
    assert!(!chord(&mut rt, "ArrowRight", ctrl));
    assert_eq!(focused(&rt), "ab:clear");

    // Return to archive and activate via Enter.
    assert!(key(&mut rt, "Home"));
    assert!(key(&mut rt, "Enter"));
    assert_eq!(rt.state().actions_fired, vec!["archive"]);
}

#[test]
fn action_bar_escape_clears_only_without_modifiers() {
    let mut rt = runtime();
    assert!(rt.focus("ab:act:archive"));

    for m in [
        Mods {
            ctrl: true,
            ..Mods::default()
        },
        Mods {
            cmd: true,
            ..Mods::default()
        },
        Mods {
            alt: true,
            ..Mods::default()
        },
        Mods {
            shift: true,
            ..Mods::default()
        },
    ] {
        assert!(
            !chord(&mut rt, "Escape", m),
            "ActionBar must ignore Escape with modifiers {m:?}"
        );
    }
    assert_eq!(rt.state().cleared, 0);

    assert!(key(&mut rt, "Escape"));
    assert_eq!(rt.state().cleared, 1);
}

// ---- AlignmentMatrix ----

#[test]
fn alignment_matrix_supports_arrows_home_end_and_guards_modifier_chords() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "align")["role"], "radio-group");
    assert!(rt.focus("align:1-1"));

    // Modifier chords must not hijack arrow or Home/End navigation.
    for (k, m) in [
        (
            "ArrowRight",
            Mods {
                cmd: true,
                ..Mods::default()
            },
        ),
        (
            "ArrowRight",
            Mods {
                ctrl: true,
                ..Mods::default()
            },
        ),
        (
            "ArrowLeft",
            Mods {
                alt: true,
                ..Mods::default()
            },
        ),
        (
            "ArrowDown",
            Mods {
                shift: true,
                ..Mods::default()
            },
        ),
        (
            "Home",
            Mods {
                ctrl: true,
                ..Mods::default()
            },
        ),
        (
            "End",
            Mods {
                cmd: true,
                ..Mods::default()
            },
        ),
    ] {
        assert!(
            !chord(&mut rt, k, m),
            "AlignmentMatrix must ignore {k} with {m:?}"
        );
    }
    assert_eq!(rt.state().align, AlignPos::Center);
    assert_eq!(focused(&rt), "align:1-1");

    // Plain arrows step and move focus.
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    assert_eq!(rt.state().align, AlignPos::CenterRight);
    assert_eq!(focused(&rt), "align:2-1");

    // Home jumps to TopLeft (0, 0).
    assert!(key(&mut rt, "Home"));
    rt.frame();
    assert_eq!(rt.state().align, AlignPos::TopLeft);
    assert_eq!(focused(&rt), "align:0-0");

    // End jumps to BottomRight (2, 2).
    assert!(key(&mut rt, "End"));
    rt.frame();
    assert_eq!(rt.state().align, AlignPos::BottomRight);
    assert_eq!(focused(&rt), "align:2-2");

    // Plain ArrowUp steps from BottomRight to CenterRight.
    assert!(key(&mut rt, "ArrowUp"));
    rt.frame();
    assert_eq!(rt.state().align, AlignPos::CenterRight);
    assert_eq!(focused(&rt), "align:2-1");
}

// ---- 0 Hz Idle Settle ----

#[test]
fn widgets_settle_to_zero_hz_idle_after_interaction() {
    let mut rt = runtime();
    assert!(rt.focus("sort:alpha"));
    assert!(alt(&mut rt, "ArrowDown"));
    assert!(rt.focus("ab:act:archive"));
    assert!(key(&mut rt, "ArrowRight"));
    assert!(rt.focus("align:1-1"));
    assert!(key(&mut rt, "Home"));

    rt.advance(1.0);
    rt.frame();
    assert!(!rt.is_animating(), "no idle animations after settling");
    assert!(!rt.is_dirty(), "zero dirty state at rest (0 Hz idle CPU)");
}
