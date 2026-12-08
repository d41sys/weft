//! Navigation: buttons, menus, and the parts that move a person between places. One doc page per
//! catalog entry of the group; the pages are split by family into the files below, and keep
//! their demo models in [`NavigationState`].

mod actions;
mod bars;
mod menus;
mod routes;

use std::collections::HashMap;

use weft::{Align, Cx, El, wrap_row};
use weft_kit::{
    ContextMenuModel, DownloadState, DropdownModel, HeaderMenuModel, MenubarModel, NavModel,
    PageTabsModel, SidebarModel, TabsModel, Text, TextInk, TypeSize,
};

use crate::App;

/// The demo models of the Navigation pages: `App::nav_overlay_status.navigation`.
pub struct NavigationState {
    /// What the last interaction on each page did, keyed by the page id.
    notes: HashMap<&'static str, String>,
    // Button, IconButton.
    saving: bool,
    starred: bool,
    // ToggleButton, ToggleGroup.
    bold: bool,
    italic: bool,
    underline: bool,
    muted: bool,
    align: String,
    marks: Vec<String>,
    view: String,
    // SplitButton, CopyButton, ConfirmButton, HoldToConfirm, DownloadButton, Arrow.
    split_open: bool,
    split_danger_open: bool,
    copied: Option<&'static str>,
    armed: Option<&'static str>,
    hold: f32,
    download: DownloadState,
    arrow_on: bool,
    // SegmentedControl.
    range: usize,
    layout: usize,
    align_seg: usize,
    track: usize,
    side: usize,
    // Dropdown, Option, ContextMenu, Menubar.
    sort_menu: DropdownModel,
    sort: usize,
    more_menu: DropdownModel,
    panel_menu: DropdownModel,
    picked: usize,
    checks: [bool; 3],
    ctx: ContextMenuModel,
    pinned: bool,
    menubar: MenubarModel,
    wrap_lines: bool,
    minimap: bool,
    // NavIcon.
    nav_icon_open: bool,
    // Nav, Sidebar, NavigationRail, HeaderMenu.
    nav: NavModel,
    nav_path: String,
    nav_subtle: bool,
    nav_density: usize,
    nav_collapsed: bool,
    sidebar: SidebarModel,
    sidebar_rows: Vec<(String, String)>,
    sidebar_selected: String,
    rail: String,
    rail_compact: String,
    header: HeaderMenuModel,
    header_narrow: HeaderMenuModel,
    header_path: String,
    // Breadcrumbs, Pagination.
    depth: usize,
    page: usize,
    page_small: usize,
    // Tabs, PageTabs, TabBar, TabGroups, Steps.
    tab: usize,
    tab_pill: usize,
    tab_side: usize,
    files: Vec<String>,
    file: usize,
    files_model: TabsModel,
    route: String,
    slow_route: String,
    slow_tabs: PageTabsModel,
    bar_tab: String,
    bar_more: bool,
    group_tab: String,
    group_folded: [bool; 2],
    group_tabs: Vec<(&'static str, Option<&'static str>)>,
    step: usize,
    // Toolbar, ActionBar, MicroActionBar, SpeedDial, BloomMenu, Dock.
    tool_bold: bool,
    tool_italic: bool,
    tool_align: usize,
    chosen: [bool; 4],
    likes: u32,
    liked: bool,
    saved: bool,
    shared: bool,
    dial_open: bool,
    bloom_open: bool,
    dock: usize,
}

impl Default for NavigationState {
    fn default() -> NavigationState {
        NavigationState {
            notes: HashMap::new(),
            saving: false,
            starred: false,
            bold: true,
            italic: false,
            underline: false,
            muted: false,
            align: "left".into(),
            marks: vec!["bold".into()],
            view: "list".into(),
            split_open: false,
            split_danger_open: false,
            copied: None,
            armed: None,
            hold: 0.0,
            download: DownloadState::Idle,
            arrow_on: false,
            range: 1,
            layout: 0,
            align_seg: 0,
            track: 0,
            side: 0,
            sort_menu: DropdownModel::new(),
            sort: 0,
            more_menu: DropdownModel::new(),
            panel_menu: DropdownModel::new(),
            picked: 0,
            checks: [true, false, true],
            ctx: ContextMenuModel::new(),
            pinned: false,
            menubar: MenubarModel::new(),
            wrap_lines: true,
            minimap: false,
            nav_icon_open: false,
            nav: NavModel::new(),
            nav_path: "/inbox".into(),
            nav_subtle: false,
            nav_density: 1,
            nav_collapsed: false,
            sidebar: SidebarModel::new(),
            sidebar_rows: vec![
                ("atlas".into(), "Atlas".into()),
                ("beacon".into(), "Beacon".into()),
                ("cinder".into(), "Cinder".into()),
            ],
            sidebar_selected: "atlas".into(),
            rail: "inbox".into(),
            rail_compact: "files".into(),
            header: HeaderMenuModel::new(),
            header_narrow: HeaderMenuModel::new(),
            header_path: "/".into(),
            depth: 4,
            page: 6,
            page_small: 2,
            tab: 0,
            tab_pill: 1,
            tab_side: 0,
            files: vec![
                "main.rs".into(),
                "theme.rs".into(),
                "button.rs".into(),
                "README.md".into(),
            ],
            file: 1,
            files_model: TabsModel::new(),
            route: "/project/overview".into(),
            slow_route: "/report?range=week".into(),
            slow_tabs: PageTabsModel::new(),
            bar_tab: "/home".into(),
            bar_more: false,
            group_tab: "layout.rs".into(),
            group_folded: [false, false],
            group_tabs: vec![
                ("paint.rs", Some("core")),
                ("layout.rs", Some("core")),
                ("knob.rs", Some("kit")),
                ("dock.rs", Some("kit")),
                ("README.md", None),
            ],
            step: 1,
            tool_bold: true,
            tool_italic: false,
            tool_align: 0,
            chosen: [true, false, true, false],
            likes: 128,
            liked: false,
            saved: false,
            shared: false,
            dial_open: false,
            bloom_open: false,
            dock: 0,
        }
    }
}

/// The doc page of the Navigation entry `id`, or `None` for an entry of another group.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "smart-link" => actions::smart_link(s, cx),
        "button" => actions::button(s, cx),
        "icon-button" => actions::icon_button(s, cx),
        "toggle-button" => actions::toggle_button(s, cx),
        "button-group" => actions::button_group(s, cx),
        "toggle-group" => actions::toggle_group(s, cx),
        "split-button" => actions::split_button(s, cx),
        "copy-button" => actions::copy_button(s, cx),
        "confirm-button" => actions::confirm_button(s, cx),
        "hold-to-confirm" => actions::hold_to_confirm(s, cx),
        "download-button" => actions::download_button(s, cx),
        "arrow" => actions::arrow(s, cx),
        "segmented-control" => menus::segmented_control(s, cx),
        "dropdown" => menus::dropdown(s, cx),
        "option" => menus::option(s, cx),
        "context-menu" => menus::context_menu(s, cx),
        "menubar" => menus::menubar(s, cx),
        "nav-icon" => menus::nav_icon(s, cx),
        "scroll-to-top" => menus::scroll_to_top(s, cx),
        "nav" => routes::nav(s, cx),
        "sidebar" => routes::sidebar(s, cx),
        "navigation-rail" => routes::navigation_rail(s, cx),
        "header-menu" => routes::header_menu(s, cx),
        "breadcrumbs" => routes::breadcrumbs(s, cx),
        "pagination" => routes::pagination(s, cx),
        "tabs" => routes::tabs(s, cx),
        "page-tabs" => routes::page_tabs(s, cx),
        "tab-bar" => routes::tab_bar(s, cx),
        "tab-groups" => routes::tab_groups(s, cx),
        "steps" => routes::steps(s, cx),
        "toolbar" => bars::toolbar(s, cx),
        "action-bar" => bars::action_bar(s, cx),
        "micro-action-bar" => bars::micro_action_bar(s, cx),
        "speed-dial" => bars::speed_dial(s, cx),
        "bloom-menu" => bars::bloom_menu(s, cx),
        "dock" => bars::dock(s, cx),
        _ => return None,
    })
}

/// The Navigation models, from the app.
fn st(s: &mut App) -> &mut NavigationState {
    &mut s.nav_overlay_status.navigation
}

/// The Navigation models, read for a page.
fn model(s: &App) -> &NavigationState {
    &s.nav_overlay_status.navigation
}

/// Records what the last interaction on the page `id` did; [`note`] shows it.
fn say(s: &mut App, id: &'static str, words: impl Into<String>) {
    st(s).notes.insert(id, words.into());
}

/// A quiet line keyed `<id>-note` saying what the last interaction on the page did, or `idle`
/// before the first one.
fn note(s: &App, cx: &Cx, id: &'static str, idle: &str) -> El<App> {
    let words = model(s).notes.get(id).map_or(idle, String::as_str);
    Text::new(words)
        .size(TypeSize::Sm)
        .ink(TextInk::Muted)
        .build(cx)
        .key(format!("{id}-note"))
}

/// A wrapping row of demos with the kit's gap, centred on the cross axis.
fn demos(cx: &Cx) -> El<App> {
    wrap_row()
        .w_full()
        .align(Align::Center)
        .gap(cx.theme().spacing.s3)
}

/// A small mono caption over a demo, naming the option it shows.
fn caption(cx: &Cx, words: &str) -> El<App> {
    Text::new(words)
        .size(TypeSize::Xs)
        .ink(TextInk::Muted)
        .mono(true)
        .build(cx)
}
