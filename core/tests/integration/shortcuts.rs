//! Focused-subtree scoped shortcuts (`El::shortcuts`): scoping, innermost-first precedence,
//! bubbling to outer subtrees and window shortcuts, IME composition suppression, disabled subtrees,
//! and modal/overlay barriers.

use weft_core::{
    Cx, El, KeyEvent, Role, Runtime, Shortcuts, col, el, overlay, row, text, text_field,
};
use weft_platform::Scene;

#[derive(Default)]
struct App {
    log: Vec<&'static str>,
    query: String,
    modal_open: bool,
    empty_modal_open: bool,
    quiet_popup_open: bool,
    leaf_disabled: bool,
    group_disabled: bool,
    extra_open: bool,
}

fn push(tag: &'static str) -> impl Fn(&mut App, &mut weft_core::Act) + 'static {
    move |s, _| s.log.push(tag)
}

fn view(s: &App, _: &Cx) -> El<App> {
    let mut left = col()
        .key("left")
        .shortcuts(
            Shortcuts::new()
                .bind("mod+k", "left-k", push("left k"))
                .bind("mod+l", "left-l", push("left l"))
                .bind("mod+j", "left-j", push("left j"))
                .bind("mod+a", "left-a", push("left a"))
                .bind("mod+2", "jump-right", |s: &mut App, a| {
                    s.log.push("jump right");
                    a.focus("right-btn");
                })
                .bind("mod+3", "open-extra", |s: &mut App, a| {
                    s.log.push("open extra");
                    s.extra_open = true;
                    a.focus("extra-btn");
                }),
        )
        .child(
            el().key("left-btn")
                .size(80.0, 24.0)
                .focusable()
                .shortcuts(Shortcuts::new().bind("mod+e", "leaf-e", push("leaf e"))),
        )
        .child(
            col()
                .key("inner")
                .shortcuts(Shortcuts::new().bind("mod+k", "inner-k", push("inner k")))
                .child(el().key("inner-btn").size(80.0, 24.0).focusable()),
        )
        .child(el().key("on-key-btn").size(80.0, 24.0).focusable().on_key(
            |s: &mut App, ev: &KeyEvent| {
                if ev.mods.cmd && ev.key == "k" {
                    s.log.push("on_key k");
                    return true;
                }
                false
            },
        ))
        .child(
            text_field("field")
                .w(160.0)
                .value(&s.query)
                .on_change(|s: &mut App, _, v| s.query = v.to_string()),
        );

    if s.modal_open {
        // Written inside `left` so the test also proves lifted overlays never inherit `left`.
        left = left.child(
            overlay()
                .key("dlg")
                .role(Role::Dialog)
                .modal()
                .on_dismiss(|s: &mut App| s.modal_open = false)
                .shortcuts(Shortcuts::new().bind("mod+m", "modal-m", push("modal m")))
                .size(160.0, 80.0)
                .child(el().key("dlg-btn").size(80.0, 24.0).focusable()),
        );
    }

    if s.empty_modal_open {
        left = left.child(
            overlay()
                .key("empty-dlg")
                .role(Role::Dialog)
                .modal()
                .on_dismiss(|s: &mut App| s.empty_modal_open = false)
                .shortcuts(Shortcuts::new().bind("mod+m", "empty-modal-m", push("empty modal m")))
                .size(160.0, 80.0)
                .child(text("Working...")),
        );
    }

    if s.quiet_popup_open {
        left = left.child(
            overlay()
                .key("suggestions")
                .no_focus()
                .on_dismiss(|s: &mut App| s.quiet_popup_open = false)
                .size(160.0, 60.0)
                .child(text("Suggestion")),
        );
    }

    let mut right = col()
        .key("right")
        .child(el().key("right-btn").size(80.0, 24.0).focusable());
    if s.extra_open {
        right = right.child(
            el().key("extra-btn")
                .size(80.0, 24.0)
                .focusable()
                .shortcuts(Shortcuts::new().bind("mod+u", "extra-u", push("extra u"))),
        );
    }

    let disabled_group = col()
        .key("disabled-group")
        .disabled(s.group_disabled)
        .shortcuts(Shortcuts::new().bind("mod+d", "group-d", push("group d")))
        .child(
            el().key("disabled-leaf")
                .size(80.0, 24.0)
                .focusable()
                .disabled(s.leaf_disabled)
                .focus_when_disabled()
                .shortcuts(Shortcuts::new().bind("mod+x", "leaf-x", push("leaf x"))),
        );

    row()
        .key("root")
        .shortcuts(Shortcuts::new().bind("mod+r", "root-r", push("root r")))
        .child(left)
        .child(right)
        .child(disabled_group)
}

fn app() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, (480.0, 320.0), 1.0, false);
    rt.set_shortcuts(
        Shortcuts::new()
            .bind("mod+k", "win-k", push("win k"))
            .bind("mod+j", "win-j", push("win j"))
            .bind("mod+s", "win-s", push("win s")),
    );
    rt
}

fn cmd(key: &str) -> KeyEvent {
    KeyEvent::new(key).cmd()
}

#[test]
fn focused_subtree_shortcut_fires_only_while_focus_is_inside() {
    let mut rt = app();

    // Focus inside `left`: scoped shortcuts fire (including one directly on the focused leaf).
    assert!(rt.focus("left-btn"));
    assert!(rt.key_down(&cmd("k")));
    assert!(rt.key_down(&cmd("l")));
    assert!(rt.key_down(&cmd("e")));
    assert_eq!(rt.state().log, ["left k", "left l", "leaf e"]);

    // Focus moves to sibling `right`: `left` shortcuts no longer fire; window shortcut handles
    // `mod+k`, while `mod+l` and `mod+e` are unhandled.
    assert!(rt.focus("right-btn"));
    assert!(rt.key_down(&cmd("k")));
    assert!(!rt.key_down(&cmd("l")));
    assert!(!rt.key_down(&cmd("e")));
    assert_eq!(rt.state().log, ["left k", "left l", "leaf e", "win k"]);

    // Blur (nothing focused): `left` still does not fire; window shortcut and root shortcut work.
    rt.blur();
    assert!(!rt.key_down(&cmd("l")));
    assert!(rt.key_down(&cmd("k")));
    assert!(rt.key_down(&cmd("r")));
    assert_eq!(
        rt.state().log,
        ["left k", "left l", "leaf e", "win k", "win k", "root r"]
    );
}

#[test]
fn innermost_subtree_takes_precedence_and_unmatched_chords_bubble_to_outer_then_window() {
    let mut rt = app();

    assert!(rt.focus("inner-btn"));
    // Inner overrides outer (`left`) and window for `mod+k`.
    assert!(rt.key_down(&cmd("k")));
    // Unmatched by inner -> bubbles to `left` (which overrides window for `mod+j`).
    assert!(rt.key_down(&cmd("j")));
    // Unmatched by inner and `left` -> bubbles to `root`.
    assert!(rt.key_down(&cmd("r")));
    // Unmatched by all subtrees -> falls back to window shortcuts.
    assert!(rt.key_down(&cmd("s")));
    // Unbound everywhere -> returns false and runs nothing.
    assert!(!rt.key_down(&cmd("z")));
    assert_eq!(rt.state().log, ["inner k", "left j", "root r", "win s"]);

    // Moving focus to a sibling inside `left` (outside `inner`) lets `left` win `mod+k`.
    assert!(rt.focus("left-btn"));
    assert!(rt.key_down(&cmd("k")));
    assert_eq!(
        rt.state().log,
        ["inner k", "left j", "root r", "win s", "left k"]
    );
}

#[test]
fn element_on_key_and_field_editing_take_precedence_over_scoped_shortcuts() {
    let mut rt = app();

    // `on_key` on the focused element intercepts `mod+k`, but passes `mod+j` through to `left`.
    assert!(rt.focus("on-key-btn"));
    assert!(rt.key_down(&cmd("k")));
    assert!(rt.key_down(&cmd("j")));
    assert_eq!(rt.state().log, ["on_key k", "left j"]);

    // A focused `text_field` takes `mod+a` (Select All) itself, while `mod+k` falls through to
    // the enclosing `left` subtree's shortcut table.
    assert!(rt.focus("field"));
    assert!(rt.key_down(&KeyEvent::new("h")));
    assert!(rt.key_down(&KeyEvent::new("i")));
    assert!(rt.key_down(&cmd("a")));
    assert!(rt.key_down(&cmd("k")));
    assert_eq!(rt.state().query, "hi");
    assert_eq!(rt.state().log, ["on_key k", "left j", "left k"]);
}

#[test]
fn ime_composition_suppresses_scoped_and_window_shortcuts() {
    let mut rt = app();
    assert!(rt.focus("field"));

    // Start composition: neither scoped (`mod+k`, `mod+l`) nor window (`mod+s`) shortcuts fire.
    rt.ime_preedit("ni", None);
    assert!(rt.key_down(&cmd("k")));
    assert!(rt.key_down(&cmd("l")));
    assert!(rt.key_down(&cmd("s")));
    assert!(rt.state().log.is_empty());

    // After commit, scoped and window shortcuts resume normally.
    rt.ime_commit("你");
    assert!(rt.key_down(&cmd("k")));
    assert!(rt.key_down(&cmd("s")));
    assert_eq!(rt.state().log, ["left k", "win s"]);

    // Cancelling composition also restores scoped shortcuts.
    rt.ime_preedit("ha", None);
    assert!(rt.key_down(&cmd("l")));
    assert_eq!(rt.state().log, ["left k", "win s"]);
    rt.ime_cancel();
    assert!(rt.key_down(&cmd("l")));
    assert_eq!(rt.state().log, ["left k", "win s", "left l"]);
}

#[test]
fn modal_overlay_barrier_blocks_background_and_root_shortcuts() {
    let mut rt = app();
    assert!(rt.focus("left-btn"));
    assert!(rt.key_down(&cmd("k")));
    assert!(rt.key_down(&cmd("r")));
    assert_eq!(rt.state().log, ["left k", "root r"]);

    // Open modal dialog (written inside `left`). Focus moves to `dlg-btn`.
    rt.update(|s, _| s.modal_open = true);
    rt.tree();
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("dlg-btn"));

    // Background subtree (`left`) and `root` behind the modal must NOT fire.
    assert!(!rt.key_down(&cmd("l")));
    assert!(!rt.key_down(&cmd("r")));
    // Modal's own scoped shortcut fires, and window-level shortcut still falls back.
    assert!(rt.key_down(&cmd("m")));
    assert!(rt.key_down(&cmd("s")));
    assert_eq!(rt.state().log, ["left k", "root r", "modal m", "win s"]);

    // Dismissing the modal with Escape restores focus to `left-btn` and re-enables `left`/`root`.
    assert!(rt.key_down(&KeyEvent::new("Escape")));
    rt.tree();
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("left-btn"));
    assert!(rt.key_down(&cmd("l")));
    assert!(rt.key_down(&cmd("r")));
    assert_eq!(
        rt.state().log,
        ["left k", "root r", "modal m", "win s", "left l", "root r"]
    );
}

#[test]
fn modal_overlay_without_focusables_blocks_background_subtree_shortcuts() {
    let mut rt = app();
    assert!(rt.focus("left-btn"));

    // Open a modal overlay that contains no focusable element (focus stays on `left-btn` in the
    // background, yet the top overlay barrier must prevent background subtree shortcuts from
    // running while letting the modal's own shortcut run).
    rt.update(|s, _| s.empty_modal_open = true);
    rt.tree();
    assert!(!rt.key_down(&cmd("l")));
    assert!(!rt.key_down(&cmd("r")));
    assert!(rt.key_down(&cmd("m")));
    assert_eq!(rt.state().log, ["empty modal m"]);
}

#[test]
fn no_focus_overlay_keeps_focused_subtree_shortcuts_active() {
    let mut rt = app();
    assert!(rt.focus("field"));
    rt.update(|s, _| s.quiet_popup_open = true);
    rt.tree();

    assert!(rt.key_down(&cmd("l")));
    assert_eq!(rt.state().log, ["left l"]);
}

#[test]
fn disabled_elements_do_not_fire_scoped_shortcuts() {
    let mut rt = app();
    rt.update(|s, _| s.leaf_disabled = true);
    assert!(rt.focus("disabled-leaf"));

    // Disabled leaf's own shortcut is skipped, while its enabled parent's shortcut still runs.
    assert!(!rt.key_down(&cmd("x")));
    assert!(rt.key_down(&cmd("d")));
    assert_eq!(rt.state().log, ["group d"]);

    // When the enclosing group is disabled, its scoped shortcut is also skipped.
    rt.update(|s, _| s.group_disabled = true);
    rt.tree();
    assert!(!rt.key_down(&cmd("d")));
    assert_eq!(rt.state().log, ["group d"]);
}

#[test]
fn scoped_shortcut_can_move_focus_via_act() {
    let mut rt = app();
    assert!(rt.focus("left-btn"));
    assert!(rt.key_down(&cmd("2")));
    rt.tree();
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("right-btn"));
    assert!(rt.key_down(&cmd("k")));
    assert_eq!(rt.state().log, ["jump right", "win k"]);
}

#[test]
fn shortcut_chosen_matches_el_shortcuts_before_first_layout() {
    let mut rt = app();
    assert!(Scene::shortcut_chosen(&mut rt, &cmd("r")));
    assert_eq!(rt.state().log, ["root r"]);
}

#[test]
fn shortcut_chosen_reflects_state_mutations_and_settles_focus_without_intervening_frame() {
    let mut rt = app();
    assert!(rt.focus("left-btn"));

    // Mutate state to open a modal without calling `frame()` or `tree()`:
    // `shortcut_chosen` must see the new modal barrier and modal shortcut immediately.
    rt.update(|s, _| s.modal_open = true);
    assert!(!Scene::shortcut_chosen(&mut rt, &cmd("l")));
    assert!(!Scene::shortcut_chosen(&mut rt, &cmd("r")));
    assert!(Scene::shortcut_chosen(&mut rt, &cmd("m")));
    assert_eq!(rt.state().log, ["modal m"]);

    // Close modal and disable the disabled group without calling `frame()` or `tree()`:
    // `shortcut_chosen` must respect the new disabled state immediately.
    rt.update(|s, _| s.modal_open = false);
    assert!(rt.focus("disabled-leaf"));
    rt.update(|s, _| s.group_disabled = true);
    assert!(!Scene::shortcut_chosen(&mut rt, &cmd("d")));
    assert_eq!(rt.state().log, ["modal m"]);

    // Run a shortcut that reveals a new element and requests focus via `Act::focus`:
    // `shortcut_chosen` must settle focus before returning without an intervening `frame()`.
    assert!(rt.focus("left-btn"));
    assert!(Scene::shortcut_chosen(&mut rt, &cmd("3")));
    assert_eq!(rt.focused().as_ref().map(|k| k.as_str()), Some("extra-btn"));
    assert!(Scene::shortcut_chosen(&mut rt, &cmd("u")));
    assert_eq!(rt.state().log, ["modal m", "open extra", "extra u"]);
}
