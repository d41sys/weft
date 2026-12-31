//! Buttons, the popover, the grouped select, the page, and tabs that close, pin and overflow: keys,
//! focus, what a tool is told, and where things are.

use crate::common;

use common::{focused, has, key, node, rect};
use weft::{Builtin, Color, Cx, El, Runtime, col, el, row};
use weft_gfx::{Cmd, Paint};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, IconButton, Page, Popover, Select, TabItem, Tabs, TabsModel,
};

struct Ui {
    pressed: Vec<&'static str>,
    loading: bool,
    popover: bool,
    under: u32,
    region: Option<usize>,
    open: bool,
    tabs: Vec<(String, bool)>,
    tab: usize,
    model: TabsModel,
    closed: Vec<usize>,
}

impl Ui {
    fn new() -> Ui {
        Ui {
            pressed: Vec::new(),
            loading: false,
            popover: false,
            under: 0,
            region: None,
            open: false,
            tabs: [
                "Pinned", "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta",
            ]
            .iter()
            .enumerate()
            .map(|(i, n)| (n.to_string(), i == 0))
            .collect(),
            tab: 1,
            model: TabsModel::new(),
            closed: Vec::new(),
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let strip = Tabs::new(
        "tabs",
        "Files",
        s.tabs
            .iter()
            .map(|(n, pinned)| {
                TabItem::new(n.clone())
                    .id(n.to_lowercase())
                    .pinned(*pinned)
                    .closable(!*pinned)
            })
            .collect::<Vec<_>>(),
    )
    .selected(s.tab)
    .on_select(|s: &mut Ui, _, i| s.tab = i)
    .on_close(
        |name| format!("Close {name}"),
        |s: &mut Ui, _, i| {
            s.closed.push(i);
            s.tabs.remove(i);
            s.tab = s.tab.min(s.tabs.len() - 1);
        },
    )
    .pinned_label("Pinned")
    .overflow_label("All files")
    .bind(&s.model, |s: &mut Ui| &mut s.model)
    .build(cx);
    let mut root = col()
        .size(600.0, 700.0)
        .fill(Color::WHITE)
        .pad(10.0)
        .gap(12.0)
        .child(
            row()
                .gap(8.0)
                .child(
                    Button::new("primary", "Save")
                        .on_press(|s: &mut Ui, _| s.pressed.push("primary"))
                        .build(cx),
                )
                .child(
                    Button::new("busy", "Saving")
                        .loading(s.loading)
                        .on_press(|s: &mut Ui, _| s.pressed.push("busy"))
                        .build(cx),
                )
                .child(
                    Button::new("off", "Off")
                        .disabled(true)
                        .on_press(|s: &mut Ui, _| s.pressed.push("off"))
                        .build(cx),
                )
                .child(
                    Button::new("danger", "Delete")
                        .variant(ButtonVariant::Primary)
                        .danger(true)
                        .icon(Builtin::Trash)
                        .build(cx),
                )
                .child(
                    IconButton::new("icon", "Settings", Builtin::Settings)
                        .on_press(|s: &mut Ui, _| s.pressed.push("icon"))
                        .build(cx),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .child(Button::new("small", "S").size(ButtonSize::Small).build(cx))
                .child(Button::new("medium", "M").build(cx))
                .child(Button::new("large", "L").size(ButtonSize::Large).build(cx))
                .child(
                    IconButton::new("icon-small", "A", Builtin::Plus)
                        .size(ButtonSize::Small)
                        .build(cx),
                )
                .child(
                    IconButton::new("icon-large", "B", Builtin::Plus)
                        .size(ButtonSize::Large)
                        .build(cx),
                ),
        )
        .child(
            el().key("opener")
                .focusable()
                .size(90.0, 30.0)
                .expanded(s.popover)
                .on_press(|s: &mut Ui| s.popover = !s.popover),
        )
        .child(
            el().key("under")
                .size(500.0, 40.0)
                .on_press(|s: &mut Ui| s.under += 1),
        )
        .child(
            Select::new("region", "Region")
                .group("Europe", ["Paris", "Berlin"])
                .group("Asia", ["Tokyo", "Seoul"])
                .separator()
                .disabled_option("Nowhere")
                .selected(s.region)
                .open(s.open)
                .on_open(|s: &mut Ui, open| s.open = open)
                .on_choose(|s: &mut Ui, i| s.region = Some(i))
                .build(cx),
        )
        .child(strip);
    if s.popover {
        root = root.child(
            Popover::new("pop", "opener", "Share this page")
                .description("Anyone with the link.")
                .close_label("Close")
                .child(Button::new("pop-go", "Copy link").build(cx))
                .on_dismiss(|s: &mut Ui, _| s.popover = false)
                .build(cx),
        );
    }
    root
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (600.0, 700.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.frame();
    rt
}

// ---- Buttons ----

#[test]
fn enter_and_space_press_a_button_and_a_tool_is_told_its_name_and_role() {
    let mut rt = runtime();
    assert!(rt.focus("primary"));
    assert!(key(&mut rt, "Enter"));
    assert!(key(&mut rt, "Space"));
    assert_eq!(rt.state().pressed, ["primary", "primary"]);
    let n = node(&mut rt, "primary");
    assert_eq!(n["role"], "button");
    assert_eq!(n["name"], "Save");
    assert!(!has(&n, "busy") && !has(&n, "disabled"));
    // An icon button is a button named for what it does.
    let n = node(&mut rt, "icon");
    assert_eq!(n["role"], "button");
    assert_eq!(n["name"], "Settings");
    assert!(rt.press_key("icon"));
    assert_eq!(rt.state().pressed.last(), Some(&"icon"));
}

#[test]
fn a_disabled_button_takes_no_press_and_no_focus_and_says_so() {
    let mut rt = runtime();
    assert!(!rt.press_key("off"));
    assert!(!rt.focus("off"));
    assert!(has(&node(&mut rt, "off"), "disabled"));
    assert!(rt.state().pressed.is_empty());
}

#[test]
fn a_loading_button_is_busy_to_tools_keeps_its_focus_and_does_nothing_when_pressed() {
    let mut rt = runtime();
    rt.update(|s, _| s.loading = true);
    rt.frame();
    assert!(has(&node(&mut rt, "busy"), "busy"), "busy to tools");
    assert!(rt.focus("busy"), "it keeps its place for the keyboard");
    key(&mut rt, "Enter");
    key(&mut rt, "Space");
    let r = rect(&mut rt, "busy");
    rt.press_at(r.center().x, r.center().y);
    assert!(rt.state().pressed.is_empty(), "no press went through");
    assert!(
        rt.rect_of("busy:busy").is_some(),
        "a spinner is shown in it"
    );
    // At rest it presses again.
    rt.update(|s, _| s.loading = false);
    rt.frame();
    assert!(rt.press_key("busy"));
    assert_eq!(rt.state().pressed, ["busy"]);
    rt.advance(1.0);
    assert!(rt.rect_of("busy:busy").is_none());
}

#[test]
fn the_sizes_have_their_heights_and_an_icon_button_is_a_square_of_it() {
    let mut rt = runtime();
    for (k, h) in [("small", 32.0), ("medium", 36.0), ("large", 40.0)] {
        assert_eq!(rect(&mut rt, k).h, h, "{k}");
    }
    for (k, side) in [("icon-small", 32.0), ("icon", 36.0), ("icon-large", 40.0)] {
        let r = rect(&mut rt, k);
        assert_eq!((r.w, r.h), (side, side), "{k}");
    }
    // The words do not make a button smaller than its height or let it spill out of it.
    let (small, large) = (rect(&mut rt, "small"), rect(&mut rt, "large"));
    assert!(small.w < large.w);
}

fn fills(rt: &mut Runtime<Ui>) -> Vec<Color> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                paint: Paint::Solid(p),
                ..
            } => Some(*p),
            _ => None,
        })
        .collect()
}

#[test]
fn a_danger_button_is_filled_in_the_danger_colour_and_a_plain_one_in_the_accent() {
    let mut rt = runtime();
    let (danger, accent) = (rt.theme().colors.danger, rt.theme().colors.accent);
    let all = fills(&mut rt);
    assert!(all.contains(&danger), "the danger button is drawn in it");
    assert!(all.contains(&accent), "the plain one in the accent");
}

// ---- Popover ----

fn open_popover(rt: &mut Runtime<Ui>) {
    assert!(rt.focus("opener"));
    key(rt, "Enter");
    rt.frame();
    assert!(rt.state().popover);
}

#[test]
fn a_popover_opens_against_its_anchor_with_the_focus_in_it_and_tells_tools_what_it_is() {
    let mut rt = runtime();
    open_popover(&mut rt);
    rt.advance(1.0);
    rt.frame();
    let (anchor, card) = (rect(&mut rt, "opener"), rect(&mut rt, "pop"));
    assert!(card.y >= anchor.bottom(), "below it: {anchor:?} {card:?}");
    assert_eq!(card.w, 280.0);
    let n = node(&mut rt, "pop");
    assert_eq!(n["role"], "dialog");
    assert_eq!(n["name"], "Share this page");
    assert_eq!(
        focused(&rt),
        "pop:close",
        "the focus is in, on its first control"
    );
    assert_eq!(node(&mut rt, "pop:close")["name"], "Close");
    assert!(has(&node(&mut rt, "opener"), "expanded"));
}

#[test]
fn escape_closes_a_popover_and_gives_the_focus_back_to_the_anchor() {
    let mut rt = runtime();
    open_popover(&mut rt);
    key(&mut rt, "Escape");
    rt.frame();
    assert!(!rt.state().popover);
    assert_eq!(focused(&rt), "opener");
    rt.advance(1.0);
    rt.frame();
    assert!(rt.rect_of("pop").is_none(), "gone once it has faded");
}

#[test]
fn a_press_outside_a_popover_closes_it_and_reaches_what_is_there_and_one_on_the_anchor_only_closes()
{
    let mut rt = runtime();
    open_popover(&mut rt);
    let under = rect(&mut rt, "under");
    rt.press_at(under.right() - 4.0, under.center().y);
    rt.frame();
    assert!(!rt.state().popover);
    assert_eq!(rt.state().under, 1, "the press went on");
    open_popover(&mut rt);
    let a = rect(&mut rt, "opener").center();
    rt.press_at(a.x, a.y);
    rt.frame();
    assert!(
        !rt.state().popover,
        "closed, and the anchor did not open it again"
    );
}

#[test]
fn the_close_button_of_a_popover_closes_it() {
    let mut rt = runtime();
    open_popover(&mut rt);
    assert!(rt.press_key("pop:close"));
    rt.frame();
    assert!(!rt.state().popover);
}

// ---- Grouped select ----

#[test]
fn headings_and_lines_in_a_select_take_no_focus_and_choosing_counts_the_options_alone() {
    let mut rt = runtime();
    assert!(rt.focus("region"));
    key(&mut rt, "ArrowDown");
    rt.frame();
    assert!(rt.state().open);
    // Entries: 0 Europe, 1 Paris, 2 Berlin, 3 line, 4 Asia, 5 Tokyo, 6 Seoul, 7 line, 8 Nowhere.
    assert_eq!(
        focused(&rt),
        "region:list:1",
        "the first option, not a heading"
    );
    key(&mut rt, "ArrowDown");
    key(&mut rt, "ArrowDown");
    assert_eq!(
        focused(&rt),
        "region:list:5",
        "past the line and the heading"
    );
    key(&mut rt, "End");
    assert_eq!(focused(&rt), "region:list:6", "the last that can be chosen");
    key(&mut rt, "ArrowUp");
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().region, Some(2), "Tokyo is the third option");
    assert!(!rt.state().open);
    assert_eq!(node(&mut rt, "region")["name"], "Tokyo");
}

#[test]
fn a_select_with_groups_names_its_headings_and_marks_the_chosen_option() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.region = Some(3);
        s.open = true;
    });
    rt.frame();
    assert_eq!(node(&mut rt, "region")["name"], "Seoul");
    assert!(has(&node(&mut rt, "region:list:6"), "selected"));
    assert!(!has(&node(&mut rt, "region:list:5"), "selected"));
    assert!(has(&node(&mut rt, "region:list:8"), "disabled"));
    // Open at the chosen option.
    assert_eq!(focused(&rt), "region:list:6");
    // A heading sits above its options.
    let (h, a) = (
        rect(&mut rt, "region:list:1"),
        rect(&mut rt, "region:list:2"),
    );
    assert!(a.y > h.y);
    // A press on the disabled option does nothing.
    let r = rect(&mut rt, "region:list:8").center();
    rt.press_at(r.x, r.y);
    assert_eq!(rt.state().region, Some(3));
}

#[test]
fn a_long_select_scrolls_beside_its_button_with_the_chosen_option_in_view() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col().size(400.0, 500.0).child(el().h(260.0)).child(
            (0..60)
                .fold(Select::new("long", "Long"), |s, i| {
                    s.option(format!("Option {i}"))
                })
                .selected(Some(40))
                .open(true)
                .build(cx),
        )
    }
    let mut rt = Runtime::new((), view, (400.0, 500.0), 1.0, false);
    rt.frame();
    rt.advance(1.0);
    let button = rt.rect_of("long").unwrap();
    let list = rt.rect_of("long:list").unwrap();
    assert!(
        list.bottom() <= button.y || list.y >= button.bottom(),
        "{list:?} lies over {button:?}"
    );
    assert!(list.h <= weft::SELECT_MAX_H + 20.0, "{list:?}");
    let chosen = rt.rect_of("long:list:40").unwrap();
    assert!(
        chosen.y >= list.y && chosen.bottom() <= list.bottom(),
        "{chosen:?} is out of {list:?}"
    );
}

// ---- Page ----

fn page_view(_: &Ui, cx: &Cx) -> El<Ui> {
    col().size(500.0, 300.0).child(
        Page::new("page", "Projects")
            .description("All of them.")
            .tool(IconButton::new("tool-search", "Search", Builtin::Search).build(cx))
            .tool(Button::new("tool-new", "New").build(cx))
            .children((0..20).map(|i| el().key(format!("row-{i}")).h(48.0)))
            .build(cx)
            .grow(1.0),
    )
}

#[test]
fn a_page_is_a_region_named_by_its_title_with_its_tools_at_the_end_of_the_header() {
    let mut rt = Runtime::new(Ui::new(), page_view, (500.0, 300.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.frame();
    let n = node(&mut rt, "page");
    assert_eq!(n["role"], "region");
    assert_eq!(n["name"], "Projects");
    assert_eq!(node(&mut rt, "page:title")["role"], "heading");
    assert_eq!(node(&mut rt, "page:tools")["role"], "toolbar");
    let (title, tools, content) = (
        rect(&mut rt, "page:title"),
        rect(&mut rt, "page:tools"),
        rect(&mut rt, "page:content"),
    );
    assert!(
        tools.x > title.right(),
        "tools after the title: {title:?} {tools:?}"
    );
    assert!(content.y > title.bottom(), "content under the header");
    assert!(
        content.bottom() <= 300.0 + 0.5,
        "the content ends where the page does: {content:?}"
    );
}

#[test]
fn the_content_of_a_page_scrolls_when_it_is_taller_than_what_is_left() {
    let mut rt = Runtime::new(Ui::new(), page_view, (500.0, 300.0), 1.0, false);
    rt.frame();
    let st = rt.scroll_state("page:content").expect("it scrolls");
    assert!(st.content.h > st.viewport.h, "{st:?}");
    rt.wheel(250.0, 200.0, 0.0, -120.0);
    rt.frame();
    assert!(rt.scroll_state("page:content").unwrap().offset.y > 0.0);
}

// ---- Tabs ----

#[test]
fn a_closable_tab_has_a_close_button_named_for_it_and_a_pinned_one_has_none() {
    let mut rt = runtime();
    assert!(rt.rect_of("tabs:pinned:close").is_none(), "pinned: kept");
    assert_eq!(node(&mut rt, "tabs:alpha:close")["name"], "Close Alpha");
    assert_eq!(
        node(&mut rt, "tabs:pinned")["description"],
        "Pinned",
        "a tool is told it is pinned"
    );
    let n = node(&mut rt, "tabs:alpha");
    assert!(has(&n, "selected"));
}

#[test]
fn the_close_button_closes_its_tab_and_does_not_open_it_first() {
    let mut rt = runtime();
    assert!(rt.press_key("tabs:beta:close"));
    rt.frame();
    assert_eq!(rt.state().closed, [2]);
    assert_eq!(rt.state().tab, 1, "the open tab is still the open one");
    assert!(rt.rect_of("tabs:beta").is_none());
}

#[test]
fn delete_closes_the_focused_tab_and_the_focus_goes_to_the_next() {
    let mut rt = runtime();
    assert!(rt.focus("tabs:alpha"));
    assert!(key(&mut rt, "Delete"));
    rt.frame();
    assert_eq!(rt.state().closed, [1]);
    assert_eq!(focused(&rt), "tabs:beta");
    // On a pinned tab it does nothing.
    key(&mut rt, "ArrowLeft");
    assert_eq!(focused(&rt), "tabs:pinned");
    key(&mut rt, "Delete");
    assert_eq!(rt.state().closed, [1], "a pinned tab stays");
}

#[test]
fn tabs_wider_than_their_strip_show_a_menu_of_them_all_that_checks_the_open_one() {
    let mut rt = runtime();
    // The strip is 580 wide and the eight tabs are about 700.
    rt.frame();
    assert!(
        rt.state().model.is_overflowing(),
        "it knows they do not fit"
    );
    assert!(rt.rect_of("tabs:more").is_some(), "the button is shown");
    assert_eq!(node(&mut rt, "tabs:more")["name"], "All files");
    assert!(rt.press_key("tabs:more"));
    rt.frame();
    assert!(rt.state().model.is_menu_open());
    let n = node(&mut rt, "tabs:menu");
    assert_eq!(n["role"], "menu");
    let items = (0..8)
        .map(|i| node(&mut rt, &format!("tabs:menu:{i}")))
        .collect::<Vec<_>>();
    assert_eq!(items[7]["name"], "Eta", "all of them, the hidden too");
    assert!(has(&items[1], "checked") && !has(&items[2], "checked"));
    // Choosing one opens it and closes the menu.
    assert!(rt.press_key("tabs:menu:7"));
    rt.frame();
    assert_eq!(rt.state().tab, 7);
    assert!(!rt.state().model.is_menu_open());
    rt.advance(1.0);
    rt.frame();
    assert!(rt.rect_of("tabs:menu").is_none());
}

#[test]
fn tabs_that_fit_have_no_menu_button() {
    let mut rt = runtime();
    rt.update(|s, _| s.tabs.truncate(3));
    rt.frame();
    rt.frame();
    assert!(!rt.state().model.is_overflowing());
    assert!(rt.rect_of("tabs:more").is_none());
}
