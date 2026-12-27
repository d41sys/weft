//! Submenus inside a menu: written with `MenuItem::submenu`, opened by the pointer after a rest
//! and by Right, closed by Left and Escape, crossed to over the items in between, and answered
//! for by the item pressed. Also the menu's own ways: a press outside it, and the button that
//! opened it.

use weft_core::{Color, Cx, Direction, El, KeyEvent, MenuItem, Point, Runtime, col, el, menu};

#[derive(Default)]
struct App {
    open: bool,
    log: Vec<String>,
    /// The page under the menu was pressed.
    page: u32,
}

fn items() -> Vec<MenuItem<App>> {
    let said = |name: &'static str| {
        MenuItem::new(name).on_press(move |s: &mut App| s.log.push(name.to_string()))
    };
    vec![
        said("New"),
        MenuItem::new("Share").submenu(vec![
            said("Mail"),
            MenuItem::new("Messages").submenu(vec![said("Work"), said("Home")]),
            MenuItem::separator(),
            said("Copy link").disabled(true),
            said("Notes"),
        ]),
        said("Open Recent"),
        MenuItem::separator(),
        said("Quit"),
    ]
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let mut root = col()
        .size(600.0, 400.0)
        .fill(Color::WHITE)
        .pad(10.0)
        .gap(10.0)
        .child(
            el().key("trigger")
                .size(80.0, 24.0)
                .focusable()
                .on_press(|s: &mut App| s.open = !s.open),
        )
        .child(
            el().key("page")
                .size(500.0, 100.0)
                .on_press(|s: &mut App| s.page += 1),
        );
    if s.open {
        root = root.child(menu(cx, "m", "trigger", items(), |s: &mut App| {
            s.open = false
        }));
    }
    root
}

fn rt() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, (600.0, 400.0), 1.0, false);
    rt.frame();
    rt
}

fn opened() -> Runtime<App> {
    let mut rt = rt();
    rt.press_key("trigger");
    rt.frame();
    rt
}

fn focused(rt: &Runtime<App>) -> String {
    rt.focused()
        .map(|k| k.as_str().to_string())
        .unwrap_or_default()
}

fn key(rt: &mut Runtime<App>, name: &str) {
    rt.key_down(&KeyEvent::new(name));
    rt.frame();
}

fn present(rt: &mut Runtime<App>, key: &str) -> bool {
    rt.rect_of(key).is_some()
}

fn centre(rt: &mut Runtime<App>, key: &str) -> Point {
    rt.rect_of(key)
        .unwrap_or_else(|| panic!("{key} is shown"))
        .center()
}

/// The clock moves `seconds`, a frame at a time.
fn wait(rt: &mut Runtime<App>, seconds: f32) {
    let mut left = seconds;
    while left > 1e-4 {
        let step = left.min(1.0 / 60.0);
        rt.advance(step);
        rt.frame();
        left -= step;
    }
}

fn delay() -> f32 {
    weft_core::Theme::light().motion.submenu_delay
}

#[test]
fn right_opens_a_submenu_and_moves_the_focus_into_it_and_left_gives_it_back() {
    let mut rt = opened();
    assert_eq!(focused(&rt), "m:0");
    assert!(
        !present(&mut rt, "m:1:sub"),
        "closed submenus are not drawn"
    );
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "m:1");
    key(&mut rt, "ArrowRight");
    assert!(present(&mut rt, "m:1:sub"));
    assert!(rt.submenu_open("m:1"));
    assert_eq!(
        focused(&rt),
        "m:1:sub:0",
        "the focus is on the first item of it"
    );
    // The submenu is beside its item, not over it.
    let (item, sub) = (rt.rect_of("m:1").unwrap(), rt.rect_of("m:1:sub").unwrap());
    assert!(sub.x >= item.right() - 1.0, "beside: {item:?} {sub:?}");
    // Down walks the submenu, skipping the line and the disabled item, and goes round.
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "m:1:sub:1");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "m:1:sub:4", "past the line and Copy link");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "m:1:sub:0", "round to the first");
    key(&mut rt, "ArrowLeft");
    assert!(!present(&mut rt, "m:1:sub"));
    assert_eq!(focused(&rt), "m:1", "back on the item");
    assert!(present(&mut rt, "m"), "the menu itself stays");
}

#[test]
fn escape_closes_the_submenu_that_has_the_focus_and_then_the_menu() {
    let mut rt = opened();
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowRight");
    assert_eq!(focused(&rt), "m:1:sub:1:sub:0", "two levels deep");
    assert!(present(&mut rt, "m:1:sub:1:sub"));
    key(&mut rt, "Escape");
    assert!(!present(&mut rt, "m:1:sub:1:sub"), "the inner one closed");
    assert!(present(&mut rt, "m:1:sub"), "the outer one did not");
    assert_eq!(focused(&rt), "m:1:sub:1");
    key(&mut rt, "Escape");
    assert!(!present(&mut rt, "m:1:sub"));
    assert!(present(&mut rt, "m"));
    assert_eq!(focused(&rt), "m:1");
    key(&mut rt, "Escape");
    assert!(!present(&mut rt, "m"), "and with nothing open, the menu");
    assert!(!rt.state().open);
}

#[test]
fn enter_on_an_item_with_a_submenu_opens_it_and_an_item_in_it_runs_and_closes_everything() {
    let mut rt = opened();
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    assert_eq!(focused(&rt), "m:1:sub:0");
    assert!(rt.state().open, "opening a submenu does not close the menu");
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().log, ["Home"]);
    assert!(!rt.state().open);
    assert!(!present(&mut rt, "m"));
    assert!(!present(&mut rt, "m:1:sub"));
    assert!(
        !rt.submenu_open("m:1"),
        "nothing stays open for the next time"
    );
}

#[test]
fn a_submenu_that_was_open_is_not_open_when_the_menu_opens_again() {
    let mut rt = opened();
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowRight");
    key(&mut rt, "Escape");
    key(&mut rt, "Escape");
    assert!(!present(&mut rt, "m"));
    rt.press_key("trigger");
    rt.frame();
    assert!(present(&mut rt, "m"));
    assert!(!present(&mut rt, "m:1:sub"));
}

#[test]
fn the_pointer_opens_a_submenu_when_it_has_rested_on_its_item_and_not_before() {
    let mut rt = opened();
    let at = centre(&mut rt, "m:1");
    rt.pointer_move(at.x, at.y);
    assert_eq!(focused(&rt), "m:1", "the item is lit at once");
    wait(&mut rt, delay() * 0.5);
    assert!(!present(&mut rt, "m:1:sub"), "not yet");
    wait(&mut rt, delay() * 0.7);
    assert!(present(&mut rt, "m:1:sub"), "after the delay");
    assert_eq!(
        focused(&rt),
        "m:1",
        "the focus stays where the pointer put it"
    );
    // Leaving for another item before the delay opens nothing.
    let mut rt = opened();
    let (a, b) = (centre(&mut rt, "m:1"), centre(&mut rt, "m:0"));
    rt.pointer_move(a.x, a.y);
    wait(&mut rt, delay() * 0.5);
    rt.pointer_move(b.x, b.y);
    wait(&mut rt, delay() * 3.0);
    assert!(!present(&mut rt, "m:1:sub"));
}

#[test]
fn leaving_the_menu_before_the_delay_cancels_the_pending_submenu() {
    // Moving the pointer off the menu onto the page before `submenu_delay` expires must not open
    // the submenu.
    let mut rt = opened();
    let a = centre(&mut rt, "m:1");
    let page = rt.rect_of("page").unwrap();
    rt.pointer_move(a.x, a.y);
    wait(&mut rt, delay() * 0.5);
    assert!(!present(&mut rt, "m:1:sub"));
    rt.pointer_move(page.right() - 5.0, page.bottom() - 5.0);
    wait(&mut rt, delay() * 2.0);
    assert!(!present(&mut rt, "m:1:sub"), "did not open after leaving");
    assert!(!rt.submenu_open("m:1"));
    assert!(!rt.is_animating(), "settled to 0 Hz idle");

    // Leaving the window altogether also prevents the pending submenu from opening.
    let mut rt = opened();
    let a = centre(&mut rt, "m:1");
    rt.pointer_move(a.x, a.y);
    wait(&mut rt, delay() * 0.5);
    rt.pointer_leave();
    wait(&mut rt, delay() * 2.0);
    assert!(
        !present(&mut rt, "m:1:sub"),
        "did not open after pointer_leave"
    );
    assert!(!rt.submenu_open("m:1"));
    assert!(!rt.is_animating(), "settled to 0 Hz idle");
}

#[test]
fn moving_focus_with_the_keyboard_before_the_delay_cancels_stale_hover_timers() {
    // Hovering an item with a submenu (when no submenu is open yet) and then moving focus away
    // with ArrowDown must cancel the pending submenu even though the pointer stays parked on it.
    let mut rt = opened();
    let a = centre(&mut rt, "m:1");
    rt.pointer_move(a.x, a.y);
    assert_eq!(focused(&rt), "m:1");
    wait(&mut rt, delay() * 0.5);
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "m:2");
    wait(&mut rt, delay() * 2.0);
    assert!(
        !present(&mut rt, "m:1:sub"),
        "pending submenu was cancelled when keyboard focus moved away"
    );
    assert!(!rt.submenu_open("m:1"));
    assert_eq!(focused(&rt), "m:2");
    assert!(!rt.is_animating(), "settled to 0 Hz idle");

    // A deferred hover timer (pointer resting on another item inside the safe triangle) is also
    // cancelled when keyboard focus moves elsewhere.
    let mut rt = opened();
    let item = rt.rect_of("m:1").unwrap();
    rt.pointer_move(item.right() - 12.0, item.center().y);
    wait(&mut rt, delay() * 1.5);
    let sub = rt.rect_of("m:1:sub").expect("submenu open");
    let below = rt.rect_of("m:2").unwrap();
    rt.pointer_move(sub.x - 8.0, below.y + 4.0);
    wait(&mut rt, delay() * 0.5);
    assert!(present(&mut rt, "m:1:sub"));
    key(&mut rt, "ArrowUp");
    assert_eq!(focused(&rt), "m:0");
    assert!(!present(&mut rt, "m:1:sub"));
    wait(&mut rt, delay() * 2.0);
    assert_eq!(
        focused(&rt),
        "m:0",
        "deferred hover item did not steal focus after keyboard moved away"
    );
    assert!(!rt.is_animating(), "settled to 0 Hz idle");
}

#[test]
fn the_pointer_moving_to_another_item_closes_the_submenu_of_the_one_it_left() {
    let mut rt = opened();
    let a = centre(&mut rt, "m:1");
    rt.pointer_move(a.x, a.y);
    wait(&mut rt, delay() * 1.5);
    assert!(present(&mut rt, "m:1:sub"));
    // Straight down from where it was: not toward the submenu.
    let b = centre(&mut rt, "m:2");
    rt.pointer_move(a.x, a.y + 4.0);
    rt.pointer_move(a.x, b.y);
    rt.frame();
    assert!(!present(&mut rt, "m:1:sub"), "closed");
    assert_eq!(focused(&rt), "m:2");
}

#[test]
fn the_pointer_may_cross_to_the_submenu_over_the_items_in_between() {
    let mut rt = opened();
    let item = rt.rect_of("m:1").unwrap();
    let start = Point::new(item.right() - 12.0, item.center().y);
    rt.pointer_move(start.x, start.y);
    wait(&mut rt, delay() * 1.5);
    let sub = rt.rect_of("m:1:sub").expect("open");
    // A step toward the submenu's lower corner lands on the item under Share (the corner is
    // lower than that): inside the triangle, the open submenu stays.
    let below = rt.rect_of("m:2").unwrap();
    let aim = Point::new(sub.x - 8.0, below.y + 4.0);
    // (That point is on the item under Share: with no submenu open it lights it.)
    let mut plain = opened();
    plain.pointer_move(aim.x, aim.y);
    assert_eq!(focused(&plain), "m:2", "the point is on Open Recent");
    rt.pointer_move(aim.x, aim.y);
    rt.frame();
    assert!(
        present(&mut rt, "m:1:sub"),
        "still open while the pointer is on its way: {start:?} {aim:?} {sub:?}"
    );
    assert_eq!(focused(&rt), "m:1", "and Share is still the lit item");
    // It arrives, and an item of the submenu is lit.
    let mail = centre(&mut rt, "m:1:sub:0");
    rt.pointer_move(mail.x, mail.y);
    rt.frame();
    assert!(present(&mut rt, "m:1:sub"));
    assert_eq!(focused(&rt), "m:1:sub:0");
}

#[test]
fn an_item_the_pointer_rests_on_inside_the_triangle_takes_its_turn_after_the_delay() {
    let mut rt = opened();
    let item = rt.rect_of("m:1").unwrap();
    rt.pointer_move(item.right() - 12.0, item.center().y);
    wait(&mut rt, delay() * 1.5);
    let sub = rt.rect_of("m:1:sub").unwrap();
    let below = rt.rect_of("m:2").unwrap();
    rt.pointer_move(sub.x - 8.0, below.y + 4.0);
    wait(&mut rt, delay() * 0.5);
    assert!(present(&mut rt, "m:1:sub"), "kept for the moment");
    wait(&mut rt, delay() * 1.5);
    assert!(
        !present(&mut rt, "m:1:sub"),
        "a pointer that stopped there meant that item"
    );
    assert_eq!(focused(&rt), "m:2");
}

#[test]
fn a_press_on_a_submenu_item_reaches_it_and_closes_the_menu() {
    let mut rt = opened();
    let a = centre(&mut rt, "m:1");
    rt.pointer_move(a.x, a.y);
    wait(&mut rt, delay() * 1.5);
    let mail = centre(&mut rt, "m:1:sub:0");
    rt.pointer_move(mail.x, mail.y);
    rt.press_at(mail.x, mail.y);
    rt.frame();
    assert_eq!(rt.state().log, ["Mail"]);
    assert!(!rt.state().open);
    assert!(!present(&mut rt, "m"));
    assert!(!present(&mut rt, "m:1:sub"));
    assert_eq!(rt.state().page, 0, "and no more than that");
}

#[test]
fn a_press_on_an_item_with_a_submenu_opens_it_and_keeps_the_menu() {
    let mut rt = opened();
    let a = centre(&mut rt, "m:1");
    rt.press_at(a.x, a.y);
    rt.frame();
    assert!(rt.state().open);
    assert!(present(&mut rt, "m:1:sub"));
    assert!(rt.state().log.is_empty());
}

#[test]
fn a_press_outside_closes_the_whole_menu_and_reaches_what_is_under_it() {
    let mut rt = opened();
    let a = centre(&mut rt, "m:1");
    rt.pointer_move(a.x, a.y);
    wait(&mut rt, delay() * 1.5);
    assert!(present(&mut rt, "m:1:sub"));
    let page = rt.rect_of("page").unwrap();
    rt.press_at(page.right() - 5.0, page.bottom() - 5.0);
    rt.frame();
    assert!(!present(&mut rt, "m"));
    assert!(!present(&mut rt, "m:1:sub"));
    assert_eq!(rt.state().page, 1, "the page under the press heard it");
}

#[test]
fn a_press_on_the_button_that_opened_the_menu_closes_it_and_does_not_open_it_again() {
    let mut rt = opened();
    let t = centre(&mut rt, "trigger");
    rt.press_at(t.x, t.y);
    rt.frame();
    assert!(
        !rt.state().open,
        "closed, and the button did not toggle it back open"
    );
    assert!(!present(&mut rt, "m"));
}

#[test]
fn a_menu_that_is_told_not_to_lets_nothing_through() {
    fn swallowing(s: &App, cx: &Cx) -> El<App> {
        let mut root = view(s, cx);
        if s.open {
            // Replace the menu with one that swallows the press.
            root = col()
                .size(600.0, 400.0)
                .child(
                    el().key("page")
                        .size(500.0, 100.0)
                        .on_press(|s: &mut App| s.page += 1),
                )
                .child(
                    menu(cx, "m", "trigger", items(), |s: &mut App| s.open = false)
                        .press_through(false),
                );
        }
        root
    }
    let mut rt = Runtime::new(App::default(), swallowing, (600.0, 400.0), 1.0, false);
    rt.update(|s, _| s.open = true);
    rt.frame();
    rt.press_at(300.0, 60.0);
    rt.frame();
    assert!(!rt.state().open);
    assert_eq!(rt.state().page, 0);
}

#[test]
fn laid_out_right_to_left_left_opens_a_submenu_which_is_on_the_left_and_right_closes_it() {
    let mut rt = opened();
    rt.set_direction(Direction::Rtl);
    rt.frame();
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "m:1");
    key(&mut rt, "ArrowRight");
    assert!(!present(&mut rt, "m:1:sub"), "Right does not open it");
    key(&mut rt, "ArrowLeft");
    let (item, sub) = (
        rt.rect_of("m:1").unwrap(),
        rt.rect_of("m:1:sub").expect("open"),
    );
    assert!(sub.right() <= item.x + 1.0, "on the left: {item:?} {sub:?}");
    key(&mut rt, "ArrowRight");
    assert!(!present(&mut rt, "m:1:sub"), "Right closes it");
    assert_eq!(focused(&rt), "m:1");
}

#[test]
fn a_submenu_with_no_room_on_either_side_is_whole_over_its_menu_and_answers_the_pointer() {
    let sizes = |rt: &mut Runtime<App>| {
        ["m:1:sub", "m:1:sub:1:sub"].map(|k| rt.rect_of(k).expect("open").size())
    };
    let into_both = |rt: &mut Runtime<App>| {
        for name in ["ArrowDown", "ArrowRight", "ArrowDown", "ArrowRight"] {
            key(rt, name);
        }
    };
    let mut wide = opened();
    into_both(&mut wide);
    let natural = sizes(&mut wide);
    // Room for the menu and a part of one submenu.
    let menu_w = wide.rect_of("m").unwrap().w;
    let width = menu_w + natural[0].w * 0.6;
    let narrow = || {
        let mut rt = Runtime::new(App::default(), view, (width, 400.0), 1.0, false);
        rt.frame();
        rt.press_key("trigger");
        rt.frame();
        rt
    };
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut rt = narrow();
        rt.set_direction(direction);
        rt.frame();
        for name in ["m:1", "m:1:sub:1"] {
            let at = centre(&mut rt, name);
            rt.press_at(at.x, at.y);
            rt.frame();
        }
        assert_eq!(sizes(&mut rt), natural, "as big as with room");
        for k in ["m:1:sub", "m:1:sub:1:sub"] {
            let r = rt.rect_of(k).unwrap();
            assert!(r.x >= 8.0 && r.right() <= width - 8.0, "{k} {r:?}");
        }
    }

    // It opens under a pointer that rests on the item, and stays.
    let mut rt = narrow();
    let item = rt.rect_of("m:1").unwrap();
    rt.pointer_move(item.right() - 4.0, item.center().y);
    wait(&mut rt, delay() * 1.5);
    let sub = rt.rect_of("m:1:sub").expect("open");
    assert!(sub.x < item.right() - 4.0, "over the pointer: {sub:?}");
    wait(&mut rt, delay() * 3.0);
    assert!(present(&mut rt, "m:1:sub"));
    // An item of the menu it leaves in sight closes it.
    let above = rt.rect_of("m:0").unwrap();
    rt.pointer_move(above.x + 4.0, above.center().y);
    wait(&mut rt, delay() * 1.5);
    assert!(!present(&mut rt, "m:1:sub"));
    assert_eq!(focused(&rt), "m:0");
}

#[test]
fn the_item_that_opens_a_submenu_says_so_to_tools() {
    let mut rt = opened();
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().expect("a tool is attached");
    fn find<'a>(n: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        if n["key"] == key {
            return Some(n);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let share = find(&tree, "m:1").expect("the item");
    let states = share["states"].to_string();
    assert!(states.contains("collapsed"), "closed: {share}");
    assert!(
        share.to_string().contains("menu"),
        "it has a menu popup: {share}"
    );
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowRight");
    let tree = rt.a11y_json().unwrap();
    let share = find(&tree, "m:1").unwrap();
    assert!(
        share["states"].to_string().contains("expanded"),
        "open: {share}"
    );
    assert!(
        find(&tree, "m:1:sub").is_some(),
        "the submenu is in the tree"
    );
}

#[test]
fn a_modal_above_a_menu_closes_its_open_submenu_and_blocks_it() {
    use weft_core::{Role, overlay};

    #[derive(Default)]
    struct Layered {
        menu: bool,
        modal: bool,
        log: Vec<String>,
    }

    fn layered_view(s: &Layered, cx: &Cx) -> El<Layered> {
        let mut root = col().size(600.0, 400.0).pad(10.0).child(
            el().key("trigger")
                .size(80.0, 24.0)
                .focusable()
                .on_press(|s: &mut Layered| s.menu = true),
        );
        if s.menu {
            let items = vec![
                MenuItem::new("New").on_press(|s: &mut Layered| s.log.push("New".into())),
                MenuItem::new("Share").submenu(vec![
                    MenuItem::new("Mail").on_press(|s: &mut Layered| s.log.push("Mail".into())),
                ]),
            ];
            root = root.child(menu(cx, "m", "trigger", items, |s: &mut Layered| {
                s.menu = false
            }));
        }
        if s.modal {
            root = root.child(
                overlay()
                    .key("modal")
                    .role(Role::Dialog)
                    .size(120.0, 60.0)
                    .child(el().key("modal-body").size(80.0, 24.0)),
            );
        }
        root
    }

    let mut rt = Runtime::new(Layered::default(), layered_view, (600.0, 400.0), 1.0, false);
    rt.press_key("trigger");
    rt.frame();
    let share = rt.rect_of("m:1").unwrap().center();
    rt.pointer_move(share.x, share.y);
    let mut left = delay() * 1.5;
    while left > 1e-4 {
        let step = left.min(1.0 / 60.0);
        rt.advance(step);
        rt.frame();
        left -= step;
    }
    let mail = rt.rect_of("m:1:sub:0").expect("submenu opened").center();

    // Open an unfocusable modal dialog on top of the menu: focus clears, submenu closes,
    // and clicking where the submenu was cannot pierce through.
    rt.update(|s, _| s.modal = true);
    rt.frame();
    assert!(!rt.submenu_open("m:1"), "modal focus change closes submenu");
    assert!(rt.rect_of("m:1:sub:0").is_none());
    rt.press_at(mail.x, mail.y);
    rt.frame();
    assert!(rt.state().log.is_empty());
}
