//! WCAG / WAI-ARIA 1.2 accessibility and interaction regressions for `Tree`, `ContextMenu`,
//! `Select`, `Link`, and `CodeBlock::command` (Issue #284).

#![forbid(unsafe_code)]

mod common;

use common::{focused, has, key, list, node, rect};
use serde_json::Value;
use weft::{
    Builtin, Color, Cx, Direction, El, KeyEvent, Live, Runtime, announced, col, el, row, text,
};
use weft_gfx::{Cmd, Paint};
use weft_kit::{
    CodeBlock, ContextMenu, ContextMenuModel, FileTree, Link, LinkUnderline, Load, MenuOption,
    Select, TreeModel, TreeNode,
};

fn settle<S: 'static>(rt: &mut Runtime<S>) {
    rt.frame();
    for _ in 0..120 {
        if !rt.is_animating() && !rt.is_dirty() {
            break;
        }
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
}

fn find_all(n: &Value, pred: &dyn Fn(&Value) -> bool, out: &mut Vec<Value>) {
    if pred(n) {
        out.push(n.clone());
    }
    for c in n["children"].as_array().into_iter().flatten() {
        find_all(c, pred, out);
    }
}

// ---- Tree ----

struct TreeUi {
    tree: TreeModel,
    loads: Vec<String>,
    rtl: bool,
}

impl TreeUi {
    fn new() -> Self {
        let mut tree = TreeModel::new(false);
        tree.set_roots([
            FileTree::folder("empty", "Empty folder"),
            FileTree::folder("loading", "Lazy folder"),
            FileTree::file("sibling", "sibling.rs"),
            FileTree::folder("populated", "Populated"),
        ]);
        // Empty folder is loaded with 0 children and pre-expanded.
        tree.set_children("empty", []);
        tree.expand("empty");
        // Populated folder has one child.
        tree.set_children("populated", [FileTree::file("populated/child", "child.rs")]);
        Self {
            tree,
            loads: Vec::new(),
            rtl: false,
        }
    }
}

fn tree_view(s: &TreeUi, cx: &Cx) -> El<TreeUi> {
    col()
        .size(400.0, 400.0)
        .pad(8.0)
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .child(
            FileTree::tree(
                "tr",
                "Project files",
                &s.tree,
                |s: &TreeUi| &s.tree,
                |s: &mut TreeUi| &mut s.tree,
            )
            .height(300.0)
            .loading_label("Loading")
            .on_load(|s: &mut TreeUi, _, id| s.loads.push(id))
            .build(cx),
        )
}

fn tree_rt() -> Runtime<TreeUi> {
    let mut rt = Runtime::new(TreeUi::new(), tree_view, (400.0, 400.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.frame();
    rt
}

#[test]
fn tree_right_arrow_on_empty_or_loading_branch_stays_put_and_nonempty_enters_child() {
    let mut rt = tree_rt();
    assert!(rt.focus("tr"));

    // Move to "empty" (pre-expanded, 0 children). Right Arrow must NOT jump to "loading".
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("empty"));
    assert!(rt.state().tree.is_expanded("empty"));
    assert!(
        !key(&mut rt, "ArrowRight"),
        "Right Arrow on expanded empty branch must not move to next sibling"
    );
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("empty"));

    // Move to "loading" (unloaded). First Right Arrow expands and triggers on_load -> Loading.
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("loading"));
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    assert_eq!(rt.state().loads, ["loading"]);
    assert_eq!(rt.state().tree.load_state("loading"), Some(Load::Loading));
    assert!(rt.state().tree.is_expanded("loading"));

    // Second Right Arrow while loading (0 loaded children) must NOT jump to "sibling".
    assert!(
        !key(&mut rt, "ArrowRight"),
        "Right Arrow on loading branch must not jump to next sibling"
    );
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("loading"));

    // Move to "populated" (collapsed, 1 child). First Right expands, second enters first child.
    assert!(key(&mut rt, "ArrowDown"));
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("populated"));
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    assert!(rt.state().tree.is_expanded("populated"));
    assert_eq!(rt.state().tree.active(), Some("populated"));
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    assert_eq!(
        rt.state().tree.active(),
        Some("populated/child"),
        "Right Arrow on expanded branch with children moves to first child"
    );
}

#[test]
fn tree_rtl_left_arrow_guards_empty_branch_and_enters_populated_child() {
    let mut rt = tree_rt();
    rt.update(|s, _| s.rtl = true);
    rt.frame();
    assert!(rt.focus("tr"));

    // On expanded empty branch in RTL, ArrowLeft is forward and must stay on "empty".
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("empty"));
    assert!(!key(&mut rt, "ArrowLeft"));
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("empty"));

    // Move to "populated": first ArrowLeft expands, second enters first child.
    assert!(key(&mut rt, "ArrowDown"));
    assert!(key(&mut rt, "ArrowDown"));
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("populated"));
    assert!(key(&mut rt, "ArrowLeft"));
    rt.frame();
    assert!(key(&mut rt, "ArrowLeft"));
    rt.frame();
    assert_eq!(rt.state().tree.active(), Some("populated/child"));
}

#[test]
fn tree_paints_visible_focus_ring_when_keyboard_focused() {
    let mut rt = tree_rt();
    let expected_ring = rt.theme().colors.focus_ring;
    assert!(expected_ring.a > 0.0, "theme focus_ring must be visible");

    // Keyboard focus via Tab enables focus_visible.
    assert!(key(&mut rt, "Tab"));
    assert_eq!(focused(&rt), "tr");
    let tree_rect = rect(&mut rt, "tr");
    let cmds = rt.frame().cmds.clone();

    let has_ring = cmds.iter().any(|cmd| match cmd {
        Cmd::Border {
            rect: r, colors, ..
        } => {
            colors.top == expected_ring
                && r.x <= tree_rect.x
                && r.y <= tree_rect.y
                && r.w >= tree_rect.w
                && r.h >= tree_rect.h
        }
        _ => false,
    });
    assert!(
        has_ring,
        "Tree must paint theme focus_ring when keyboard-focused"
    );
}

#[test]
fn tree_a11y_vertical_busy_loading_and_hidden_row_icons() {
    let mut rt = tree_rt();

    // Role::Tree has vertical orientation.
    let tree_node = node(&mut rt, "tr");
    assert_eq!(tree_node["role"], "tree");
    assert!(
        has(&tree_node, "vertical"),
        "Role::Tree must expose vertical orientation"
    );

    // Every image inside a TreeItem (disclosure chevron + file icon) is a11y_hidden.
    let empty_item = node(&mut rt, "tr:empty");
    assert_eq!(empty_item["role"], "tree-item");
    let mut images = Vec::new();
    find_all(&empty_item, &|v| v["role"] == "image", &mut images);
    assert!(
        images.len() >= 2,
        "expected chevron and row icon images in TreeItem, got {}",
        images.len()
    );
    for img in &images {
        assert!(
            has(img, "hidden"),
            "decorative icon inside TreeItem must be a11y_hidden: {img}"
        );
    }

    // Loading TreeItem exposes busy state until children arrive.
    assert!(!has(&node(&mut rt, "tr:loading"), "busy"));
    assert!(rt.focus("tr"));
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowRight");
    rt.frame();
    assert_eq!(rt.state().tree.load_state("loading"), Some(Load::Loading));
    assert!(
        has(&node(&mut rt, "tr:loading"), "busy"),
        "loading TreeItem must expose busy state"
    );

    rt.update(|s, _| {
        s.tree
            .set_children("loading", [TreeNode::leaf("loading/a", "a.txt")]);
    });
    rt.frame();
    assert!(
        !has(&node(&mut rt, "tr:loading"), "busy"),
        "loaded TreeItem must clear busy state"
    );
}

// ---- ContextMenu ----

struct CtxUi {
    menu: ContextMenuModel,
    picked: Vec<&'static str>,
}

fn ctx_view(s: &CtxUi, cx: &Cx) -> El<CtxUi> {
    let target = row()
        .key("ctx-target")
        .focusable()
        .size(180.0, 40.0)
        .child(text("Target item"));
    col().size(400.0, 300.0).pad(16.0).child(
        ContextMenu::new("ctx", target)
            .items(vec![
                MenuOption::new("Rename").on_press(|s: &mut CtxUi, _| s.picked.push("rename")),
                MenuOption::new("Delete").on_press(|s: &mut CtxUi, _| s.picked.push("delete")),
            ])
            .bind(&s.menu, |s: &mut CtxUi| &mut s.menu)
            .build(cx),
    )
}

#[test]
fn context_menu_has_popup_preserves_target_geometry_and_restores_focus_on_escape() {
    let mut rt = Runtime::new(
        CtxUi {
            menu: ContextMenuModel::new(),
            picked: Vec::new(),
        },
        ctx_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.frame();

    // Target declares has_popup = menu.
    let closed_node = node(&mut rt, "ctx-target");
    assert_eq!(closed_node["popup"], "menu");
    let closed_rect = rect(&mut rt, "ctx-target");

    // Focus target, open via right-click.
    assert!(rt.focus("ctx-target"));
    assert_eq!(focused(&rt), "ctx-target");
    assert!(rt.context_click(closed_rect.center().x, closed_rect.center().y));
    rt.frame();
    assert!(rt.state().menu.is_open());
    assert!(rt.rect_of("ctx:menu").is_some());

    // Target geometry must NOT mutate (no conditional .w_full() wrapper).
    assert_eq!(rect(&mut rt, "ctx-target"), closed_rect);

    // Focus moved into the menu.
    assert!(
        focused(&rt).starts_with("ctx:menu"),
        "expected focus inside ctx:menu, got {:?}",
        focused(&rt)
    );

    // Escape dismisses menu and restores focus back to target.
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert!(!rt.state().menu.is_open());
    assert_eq!(
        focused(&rt),
        "ctx-target",
        "Escape must restore focus to context menu target"
    );

    // Also verify keyboard opening via Shift+F10 and Escape focus restoration.
    assert!(rt.key_down(&KeyEvent::new("F10").shift()));
    rt.frame();
    assert!(rt.state().menu.is_open());
    assert!(focused(&rt).starts_with("ctx:menu"));
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert!(!rt.state().menu.is_open());
    assert_eq!(focused(&rt), "ctx-target");
}

fn ctx_sub_view(s: &CtxUi, cx: &Cx) -> El<CtxUi> {
    let target = row().key("ctx-target").focusable().size(180.0, 40.0);
    col().size(600.0, 400.0).pad(16.0).child(
        ContextMenu::new("ctx", target)
            .items(vec![
                MenuOption::new("Rename").on_press(|s: &mut CtxUi, _| s.picked.push("rename")),
                MenuOption::new("Share").submenu(vec![
                    MenuOption::new("Mail").on_press(|s: &mut CtxUi, _| s.picked.push("mail")),
                    MenuOption::new("Link").on_press(|s: &mut CtxUi, _| s.picked.push("link")),
                ]),
                MenuOption::new("Delete").on_press(|s: &mut CtxUi, _| s.picked.push("delete")),
            ])
            .bind(&s.menu, |s: &mut CtxUi| &mut s.menu)
            .build(cx),
    )
}

#[test]
fn context_menu_submenu_opens_after_the_pointer_rests_and_its_items_run_and_close_the_menu() {
    let mut rt = Runtime::new(
        CtxUi {
            menu: ContextMenuModel::new(),
            picked: Vec::new(),
        },
        ctx_sub_view,
        (600.0, 400.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.frame();
    let at = rect(&mut rt, "ctx-target").center();
    assert!(rt.context_click(at.x, at.y));
    rt.frame();
    let delay = weft::Theme::light().motion.submenu_delay;
    let wait = |rt: &mut Runtime<CtxUi>, seconds: f32| {
        let mut left = seconds;
        while left > 1e-4 {
            let step = left.min(1.0 / 60.0);
            rt.advance(step);
            rt.frame();
            left -= step;
        }
    };

    let share = node(&mut rt, "ctx:menu:1");
    assert_eq!(share["role"], "menu-item");
    assert_eq!(share["popup"], "menu");
    let item = rect(&mut rt, "ctx:menu:1").center();
    rt.pointer_move(item.x, item.y);
    assert_eq!(focused(&rt), "ctx:menu:1", "the item is lit at once");
    wait(&mut rt, delay * 0.5);
    assert!(
        rt.rect_of("ctx:menu:1:sub").is_none(),
        "not before the delay"
    );
    wait(&mut rt, delay * 0.7);
    assert!(
        rt.rect_of("ctx:menu:1:sub").is_some(),
        "open after the delay"
    );
    assert_eq!(focused(&rt), "ctx:menu:1", "the focus stays on the item");

    // Right moves the focus into the submenu; Left gives it back and closes it.
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    assert_eq!(focused(&rt), "ctx:menu:1:sub:0");
    assert!(key(&mut rt, "ArrowLeft"));
    rt.frame();
    assert_eq!(focused(&rt), "ctx:menu:1");
    // The submenu fades out on the menu surface's exit, then is gone.
    settle(&mut rt);
    assert!(rt.rect_of("ctx:menu:1:sub").is_none());

    // A press on an item of the submenu runs it and closes the whole menu.
    assert!(key(&mut rt, "ArrowRight"));
    rt.frame();
    let link = rect(&mut rt, "ctx:menu:1:sub:1").center();
    rt.pointer_move(link.x, link.y);
    rt.press_at(link.x, link.y);
    settle(&mut rt);
    assert_eq!(rt.state().picked, vec!["link"]);
    assert!(!rt.state().menu.is_open());
}

// ---- Select ----

struct SelectUi {
    open: bool,
    selected: Option<usize>,
}

fn select_view(s: &SelectUi, cx: &Cx) -> El<SelectUi> {
    col().size(400.0, 300.0).pad(16.0).child(
        Select::new("sel", "Choose fruit")
            .option("Apple")
            .option("Pear")
            .selected(s.selected)
            .open(s.open)
            .on_open(|s: &mut SelectUi, open| s.open = open)
            .on_choose(|s: &mut SelectUi, i| s.selected = Some(i))
            .build(cx),
    )
}

#[test]
fn select_exposes_has_popup_listbox_and_controls_when_open() {
    let mut rt = Runtime::new(
        SelectUi {
            open: false,
            selected: None,
        },
        select_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.frame();

    // Closed: has_popup = listbox, no controls.
    let closed = node(&mut rt, "sel");
    assert_eq!(closed["role"], "combo-box");
    assert_eq!(closed["popup"], "listbox");
    assert!(list(&closed, "controls").is_empty());

    // Open: has_popup = listbox AND controls points to sel:list.
    assert!(rt.press_key("sel"));
    rt.frame();
    assert!(rt.state().open);
    let opened = node(&mut rt, "sel");
    assert_eq!(opened["popup"], "listbox");
    assert_eq!(list(&opened, "controls"), vec!["sel:list"]);
    let listbox = node(&mut rt, "sel:list");
    assert_eq!(listbox["role"], "list-box");

    // Close via Escape: controls omitted again, popup remains listbox.
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    assert!(!rt.state().open);
    let closed_again = node(&mut rt, "sel");
    assert_eq!(closed_again["popup"], "listbox");
    assert!(list(&closed_again, "controls").is_empty());
}

// ---- Link ----

struct LinkUi {
    clicks: u32,
}

fn link_view(_s: &LinkUi, cx: &Cx) -> El<LinkUi> {
    col()
        .size(400.0, 300.0)
        .pad(16.0)
        .gap(12.0)
        .child(
            Link::new("hover-link", "Hover underline")
                .on_press(|s: &mut LinkUi, _| s.clicks += 1)
                .build(cx),
        )
        .child(
            Link::new("ext-link", "External docs")
                .external(true)
                .icon(Builtin::BookOpen)
                .build(cx),
        )
        .child(
            Link::new("always-link", "Always underline")
                .underline(LinkUnderline::Always)
                .build(cx),
        )
        .child(
            Link::new("none-link", "Never underline")
                .underline(LinkUnderline::None)
                .build(cx),
        )
        .child(
            Link::new("disabled-link", "Disabled hover")
                .disabled(true)
                .build(cx),
        )
}

fn has_underline_in(cmds: &[Cmd], within: weft::Rect) -> bool {
    // Track PushLayer opacity stack so 0-opacity reveal layers are excluded.
    let mut alpha_stack = vec![1.0_f32];
    for cmd in cmds {
        match cmd {
            Cmd::PushLayer(layer) => {
                let prev = *alpha_stack.last().unwrap_or(&1.0);
                alpha_stack.push(prev * layer.opacity);
            }
            Cmd::PopLayer => {
                alpha_stack.pop();
            }
            Cmd::Rect {
                rect: r,
                paint: Paint::Solid(c),
                ..
            } => {
                let eff_alpha = c.a * alpha_stack.last().copied().unwrap_or(1.0);
                if eff_alpha > 0.05
                    && (r.h - 1.0).abs() < 0.1
                    && r.w > 10.0
                    && r.x >= within.x - 1.0
                    && r.y >= within.y - 1.0
                    && r.x + r.w <= within.x + within.w + 1.0
                    && r.y + r.h <= within.y + within.h + 1.0
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

#[test]
fn link_hover_underline_reveals_on_text_hover_and_external_describes_target() {
    let mut rt = Runtime::new(LinkUi { clicks: 0 }, link_view, (400.0, 300.0), 1.0, false);
    rt.set_a11y_active(true);
    settle(&mut rt);

    let hover_r = rect(&mut rt, "hover-link");
    let always_r = rect(&mut rt, "always-link");
    let none_r = rect(&mut rt, "none-link");
    let disabled_r = rect(&mut rt, "disabled-link");

    // At rest: Always paints underline; Hover, None, Disabled do not.
    let rest_cmds = rt.frame().cmds.clone();
    assert!(has_underline_in(&rest_cmds, always_r));
    assert!(!has_underline_in(&rest_cmds, hover_r));
    assert!(!has_underline_in(&rest_cmds, none_r));
    assert!(!has_underline_in(&rest_cmds, disabled_r));

    // Hover over the link text (upper half, NOT the 1px bottom hairline): underline paints!
    rt.pointer_move(hover_r.x + 24.0, hover_r.y + 8.0);
    settle(&mut rt);
    let hovered_cmds = rt.frame().cmds.clone();
    assert!(
        has_underline_in(&hovered_cmds, hover_r),
        "LinkUnderline::Hover must reveal 1px underline when hovering link text"
    );

    // Leave link -> underline disappears again.
    rt.pointer_move(390.0, 290.0);
    settle(&mut rt);
    assert!(!has_underline_in(&rt.frame().cmds.clone(), hover_r));

    // Keyboard focus on Hover link -> underline stays visible even without hover.
    assert!(rt.focus("hover-link"));
    settle(&mut rt);
    assert!(
        has_underline_in(&rt.frame().cmds.clone(), hover_r),
        "LinkUnderline::Hover must show underline when keyboard-focused"
    );

    // Hovering disabled link or None link must NOT paint an underline.
    rt.pointer_move(disabled_r.x + 20.0, disabled_r.y + 8.0);
    settle(&mut rt);
    assert!(!has_underline_in(&rt.frame().cmds.clone(), disabled_r));

    rt.pointer_move(none_r.x + 20.0, none_r.y + 8.0);
    settle(&mut rt);
    assert!(!has_underline_in(&rt.frame().cmds.clone(), none_r));

    // External link emits description "Opens externally"; internal link does not.
    let ext = node(&mut rt, "ext-link");
    assert_eq!(ext["role"], "link");
    assert_eq!(ext["description"], "Opens externally");
    let internal = node(&mut rt, "hover-link");
    assert!(internal.get("description").is_none());
}

// ---- Snippet ----

struct SnippetUi {
    copied: bool,
}

fn snippet_view(s: &SnippetUi, cx: &Cx) -> El<SnippetUi> {
    col().size(500.0, 200.0).pad(16.0).selectable().child(
        CodeBlock::new("snip", "sh", "cargo add weft-kit")
            .command("$")
            .copy("Copy command", s.copied)
            .on_copy(|s: &mut SnippetUi, a| {
                s.copied = true;
                a.announce("Copied to clipboard", Live::Polite);
            })
            .build(cx),
    )
}

#[test]
fn snippet_hides_prompt_from_a11y_marks_unselectable_and_announces_copy() {
    let mut rt = Runtime::new(
        SnippetUi { copied: false },
        snippet_view,
        (500.0, 200.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.frame();
    // Flush initial AccessKit tree so subsequent updates capture the live announcement.
    let _ = rt.a11y_update();

    // Prompt "$" is marked a11y_hidden in AccessKit, while command text is exposed.
    let snip_node = node(&mut rt, "snip");
    let mut labels = Vec::new();
    find_all(&snip_node, &|v| v["role"] == "label", &mut labels);
    let prompt_label = labels
        .iter()
        .find(|v| v["name"] == "$")
        .expect("prompt label node present");
    assert!(
        has(prompt_label, "hidden"),
        "decorative prompt must be a11y_hidden: {prompt_label}"
    );
    let cmd_label = labels
        .iter()
        .find(|v| v["name"] == "cargo add weft-kit")
        .expect("command text label node present");
    assert!(
        !has(cmd_label, "hidden"),
        "command text must remain visible to assistive tech"
    );

    // Select all inside a selectable container: prompt "$" is unselectable so only the command is selected.
    assert!(rt.key_down(&KeyEvent::new("a").cmd()));
    rt.frame();
    assert_eq!(
        rt.selected_text().as_deref(),
        Some("cargo add weft-kit"),
        "prompt must be excluded by .unselectable()"
    );

    // Pressing copy button copies payload, and the app's `on_copy` announces it.
    assert!(rt.press_key("snip:copy"));
    rt.frame();
    assert!(rt.state().copied);
    assert_eq!(rt.clipboard().as_deref(), Some("cargo add weft-kit"));

    let update = rt
        .a11y_update()
        .expect("copy press must produce an AccessKit update");
    let msgs = announced(&update);
    assert!(
        msgs.iter()
            .any(|(live, msg)| *live == Live::Polite && msg == "Copied to clipboard"),
        "expected polite 'Copied to clipboard' announcement, got {msgs:?}"
    );
}

// ---- 0 Hz idle settle across all 5 widgets ----

struct AllWidgetsUi {
    tree: TreeModel,
    menu: ContextMenuModel,
    select_open: bool,
    selected: Option<usize>,
    copied: bool,
}

fn all_widgets_view(s: &AllWidgetsUi, cx: &Cx) -> El<AllWidgetsUi> {
    col()
        .size(600.0, 600.0)
        .fill(Color::WHITE)
        .pad(12.0)
        .gap(12.0)
        .child(
            FileTree::tree(
                "all-tree",
                "Files",
                &s.tree,
                |s: &AllWidgetsUi| &s.tree,
                |s: &mut AllWidgetsUi| &mut s.tree,
            )
            .height(140.0)
            .build(cx),
        )
        .child(
            ContextMenu::new(
                "all-ctx",
                el().key("all-ctx-target")
                    .focusable()
                    .size(160.0, 32.0)
                    .child(text("Context target")),
            )
            .items(vec![MenuOption::new("Action")])
            .bind(&s.menu, |s: &mut AllWidgetsUi| &mut s.menu)
            .build(cx),
        )
        .child(
            Select::new("all-sel", "Pick one")
                .option("One")
                .option("Two")
                .selected(s.selected)
                .open(s.select_open)
                .on_open(|s: &mut AllWidgetsUi, open| s.select_open = open)
                .on_choose(|s: &mut AllWidgetsUi, i| s.selected = Some(i))
                .build(cx),
        )
        .child(
            row()
                .gap(12.0)
                .child(Link::new("all-link-hover", "Hover").build(cx))
                .child(
                    Link::new("all-link-ext", "External")
                        .external(true)
                        .underline(LinkUnderline::Always)
                        .build(cx),
                )
                .child(
                    Link::new("all-link-none", "Plain")
                        .underline(LinkUnderline::None)
                        .build(cx),
                ),
        )
        .child(
            CodeBlock::new("all-snip", "sh", "echo ok")
                .command("$")
                .copy("Copy command", s.copied)
                .on_copy(|s: &mut AllWidgetsUi, _| s.copied = true)
                .build(cx),
        )
}

#[test]
fn all_five_widgets_settle_to_zero_hz_idle() {
    let mut tree = TreeModel::new(false);
    tree.set_roots([
        FileTree::folder("src", "src"),
        FileTree::file("README.md", "README.md"),
    ]);
    tree.set_children("src", [FileTree::file("src/lib.rs", "lib.rs")]);

    let mut rt = Runtime::new(
        AllWidgetsUi {
            tree,
            menu: ContextMenuModel::new(),
            select_open: false,
            selected: None,
            copied: false,
        },
        all_widgets_view,
        (600.0, 600.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    settle(&mut rt);

    assert!(!rt.is_dirty(), "idle scene must not remain dirty");
    assert!(!rt.is_animating(), "idle scene must settle to 0 Hz");
    assert!(!rt.is_moving(), "idle scene must have no ongoing motion");
    assert!(!rt.is_settling(), "idle scene must have finished settling");

    // Hover and leave the Link, then confirm it returns cleanly to 0 Hz idle.
    let link_r = rect(&mut rt, "all-link-hover");
    rt.pointer_move(link_r.center().x, link_r.y + 6.0);
    settle(&mut rt);
    assert!(!rt.is_animating(), "hovered link must settle to 0 Hz");
    rt.pointer_move(590.0, 590.0);
    settle(&mut rt);
    assert!(!rt.is_animating(), "unhovered link must settle to 0 Hz");
    assert!(!rt.is_dirty(), "unhovered scene must not remain dirty");
}
