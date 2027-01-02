//! Moving between places: Nav, Sidebar, NavigationRail, HeaderMenu, Breadcrumbs, Pagination,
//! Tabs, PageTabs, TabBar, TabGroups and Steps.

use weft::{Align, Builtin, Cx, El, col, row};
use weft_kit::{
    Breadcrumb, Button, ButtonSize, ButtonVariant, Card, CardStyle, GroupedTab, HeaderMenu, Nav,
    NavDensity, NavGroup, NavItem, NavVariant, NavigationRail, OptionRow, PageTab, PageTabs,
    PageTabsLook, Pagination, RailItem, Segmented, Sidebar, SidebarRow, SidebarSection, StepItem,
    StepState, Steps, TabBadge, TabBar, TabBarItem, TabGroupSpec, TabGroups, TabItem, Tabs,
    TabsVariant, Text, TextInk, Toggle, Tone, TypeSize,
};

use super::{NavigationState, model, st};
use crate::App;
use crate::doc::{DocPage, Example, caption, demos, note, say, stage_w, with_note};

/// A quiet surface standing in for the page a navigation part sits beside.
fn pane(cx: &Cx, words: impl Into<String>) -> El<App> {
    Card::new()
        .style(CardStyle::Sunken)
        .child(Text::new(words).ink(TextInk::Muted).wrap(true).build(cx))
        .build(cx)
}

fn workspace_nav(m: &NavigationState, key: &str) -> Nav<App> {
    Nav::new(key, "Workspace")
        .heading("Main")
        .item(NavItem::new("/home", "Home").icon(Builtin::Home))
        .item(
            NavItem::new("/inbox", "Inbox")
                .icon(Builtin::Inbox)
                .badge(12),
        )
        .item(
            NavItem::new("/updates", "Updates")
                .icon(Builtin::Bell)
                .dot(true),
        )
        .group(
            NavGroup::new("projects", "Projects")
                .icon(Builtin::Folder)
                .item(NavItem::new("/projects/atlas", "Atlas"))
                .item(NavItem::new("/projects/beacon", "Beacon")),
        )
        .heading("Account")
        .item(NavItem::new("/settings", "Settings").icon(Builtin::Settings))
        .item(
            NavItem::new("/billing", "Billing")
                .icon(Builtin::CreditCard)
                .disabled(true),
        )
        .path(m.nav_path.clone())
        .bind(&m.nav, |s: &mut App| &mut st(s).nav)
        .on_navigate(|s: &mut App, _, href| {
            st(s).nav_path = href.to_string();
            say(s, "nav", format!("Route: {href}"));
        })
}

pub fn nav(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let density = [
        NavDensity::Compact,
        NavDensity::Normal,
        NavDensity::Spacious,
    ][m.nav_density];
    let variant = if m.nav_subtle {
        NavVariant::Subtle
    } else {
        NavVariant::Solid
    };
    let controls = demos(cx)
        .child(
            Segmented::new("nav-density", "Density", ["Compact", "Normal", "Spacious"])
                .size(ButtonSize::Small)
                .selected(Some(m.nav_density))
                .on_select(|s: &mut App, _, i| st(s).nav_density = i)
                .build(cx),
        )
        .child(
            Toggle::new("nav-subtle", "Subtle", m.nav_subtle)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Small)
                .on_change(|s: &mut App, _, on| st(s).nav_subtle = on)
                .build(cx),
        )
        .child(
            Toggle::new("nav-collapsed", "Collapsed", m.nav_collapsed)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Small)
                .on_change(|s: &mut App, _, on| st(s).nav_collapsed = on)
                .build(cx),
        );
    let nav_width = if m.nav_collapsed { 64.0 } else { 240.0 };
    DocPage::of("nav")
        .example(
            Example::new(
                "nav-basic",
                "A side navigation",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(controls)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Start)
                            .gap(t.spacing.s3)
                            .child(
                                Card::new()
                                    .pad(t.spacing.s2)
                                    .child(
                                        workspace_nav(m, "nav-demo")
                                            .density(density)
                                            .variant(variant)
                                            .collapsed(m.nav_collapsed)
                                            .build(cx),
                                    )
                                    .build(cx)
                                    .w(nav_width)
                                    .shrink(0.0),
                            )
                            .child(pane(cx, format!("The page of {}", m.nav_path)).grow(1.0)),
                    )
                    .child(note(s, cx, "nav", "Route: /inbox")),
            )
            .description("Links, headings and groups that open; the link of the route is lit.")
            .code(
                r#"Nav::new("nav", "Workspace")
    .heading("Main")
    .item(NavItem::new("/inbox", "Inbox").icon(Builtin::Inbox).badge(12))
    .item(NavItem::new("/updates", "Updates").icon(Builtin::Bell).dot(true))
    .group(
        NavGroup::new("projects", "Projects")
            .icon(Builtin::Folder)
            .item(NavItem::new("/projects/atlas", "Atlas")),
    )
    .path(s.route.clone())
    .density(NavDensity::Normal)
    .variant(NavVariant::Solid)
    .bind(&s.nav, |s: &mut App| &mut s.nav)
    .on_navigate(|s: &mut App, _, href| s.route = href.into())
    .build(cx)"#,
            )
            .note("A link is keyed <key>:<href> and a group heading <key>:group:<id>.")
            .note("The longest href that is the route or a leading part of it wins: /settings is lit on /settings/team.")
            .note("Collapsed, only the pictures show, as icon buttons named by their words."),
        )
        .build(s, cx)
}

pub fn sidebar(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let projects = m.sidebar_rows.iter().map(|(id, label)| {
        SidebarRow::new(id.as_str(), label.as_str())
            .icon(Builtin::Folder)
            .subtitle(format!("{id}.weft.dev"))
    });
    let sections = [
        SidebarSection::new(
            "pinned",
            "Pinned",
            [
                SidebarRow::new("inbox", "Inbox")
                    .icon(Builtin::Inbox)
                    .badge("4"),
                SidebarRow::new("deploys", "Deploys")
                    .icon(Builtin::Rocket)
                    .status(Tone::Success, "Live"),
            ],
        ),
        SidebarSection::new("projects", "Projects", projects),
    ];
    let label = m
        .sidebar_rows
        .iter()
        .find(|(id, _)| *id == m.sidebar_selected)
        .map_or(m.sidebar_selected.as_str(), |(_, l)| l.as_str());
    DocPage::of("sidebar")
        .example(
            Example::new(
                "sidebar-basic",
                "Sections, rows and the rail",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        row()
                            .w_full()
                            .h(380.0)
                            .gap(t.spacing.s3)
                            .child(
                                Sidebar::new("sidebar-demo", "Projects", "Collapse sidebar", sections)
                                    .selected(Some(m.sidebar_selected.as_str()))
                                    .bind(&m.sidebar, |s: &mut App| {
                                        &mut s.nav_overlay_status.navigation.sidebar
                                    })
                                    .on_select(|s: &mut App, _, id| {
                                        st(s).sidebar_selected = id.to_string();
                                        say(s, "sidebar", format!("Opened {id}"));
                                    })
                                    .on_rename(|s: &mut App, _, id, name| {
                                        if let Some(row) =
                                            st(s).sidebar_rows.iter_mut().find(|(r, _)| r == id)
                                        {
                                            row.1 = name.to_string();
                                        }
                                        say(s, "sidebar", format!("Renamed {id} to {name}"));
                                    })
                                    .on_move(|s: &mut App, section, from, to| {
                                        if section == "projects" {
                                            let rows = &mut st(s).sidebar_rows;
                                            let row = rows.remove(from);
                                            rows.insert(to.min(rows.len()), row);
                                        }
                                    })
                                    .build(cx),
                            )
                            .child(pane(cx, format!("The project {label}")).grow(1.0)),
                    )
                    .child(note(s, cx, "sidebar", "Press a row, fold a section or collapse the pane.")),
            )
            .description("Sections fold, rows are renamed in place (F2 or a double press) and dragged to a new place.")
            .code(
                r#"Sidebar::new("side", "Projects", "Collapse sidebar", [
    SidebarSection::new("pinned", "Pinned", [
        SidebarRow::new("inbox", "Inbox").icon(Builtin::Inbox).badge("4"),
        SidebarRow::new("deploys", "Deploys").status(Tone::Success, "Live"),
    ]),
    SidebarSection::new("projects", "Projects", rows),
])
.selected(Some(&s.selected))
.bind(&s.sidebar, |s: &mut App| &mut s.sidebar)
.on_select(|s: &mut App, _, id| s.selected = id.into())
.on_rename(|s: &mut App, _, id, name| s.rename(id, name))
.on_move(|s: &mut App, section, from, to| s.reorder(section, from, to))
.build(cx)"#,
            )
            .note("Rows are keyed <key>:row:<id>, section titles <key>:section:<id> and the collapse button <key>:toggle.")
            .note("Collapsed, the pane is a rail of pictures that keeps the names for tools.")
            .note("The pane eases to its new width and what is beside it moves with it; a section unfolds with the one expand motion and its chevron turns."),
        )
        .build(s, cx)
}

pub fn navigation_rail(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    DocPage::of("navigation-rail")
        .example(
            Example::new(
                "navigation-rail-basic",
                "Labelled",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        row()
                            .w_full()
                            .h(300.0)
                            .gap(t.spacing.s3)
                            .child(
                                NavigationRail::new(
                                    "navigation-rail-app",
                                    "Sections",
                                    [
                                        RailItem::new("inbox", "Inbox", Builtin::Inbox).badge(3),
                                        RailItem::new("code", "Code", Builtin::CodeXml),
                                        RailItem::new("ship", "Ship", Builtin::Rocket),
                                    ],
                                    m.rail.as_str(),
                                )
                                .bottom_items([RailItem::new(
                                    "prefs",
                                    "Prefs",
                                    Builtin::Settings,
                                )])
                                .on_select(|s: &mut App, _, id| {
                                    say(s, "navigation-rail", format!("Destination: {id}"));
                                    st(s).rail = id;
                                })
                                .build(cx),
                            )
                            .child(pane(cx, format!("The {} view", m.rail)).grow(1.0)),
                    )
                    .child(note(s, cx, "navigation-rail", "Destination: inbox")),
            )
            .description("A vertical rail of destinations, each a square tile; the fill of the active one slides to the next.")
            .code(
                r#"NavigationRail::new("rail", "Sections", [
    RailItem::new("inbox", "Inbox", Builtin::Inbox).badge(3),
    RailItem::new("code", "Code", Builtin::CodeXml),
], s.rail.as_str())
.on_select(|s: &mut App, _, id| s.rail = id)
.build(cx)"#,
            )
            .note("Each destination is keyed <key>:r:<id>.")
            .note("A destination is a link: it highlights when pressed and never sinks."),
        )
        .example(
            Example::new(
                "navigation-rail-compact",
                "Compact, with bottom items",
                row()
                    .w_full()
                    .h(240.0)
                    .gap(t.spacing.s3)
                    .child(
                        NavigationRail::new(
                            "navigation-rail-ide",
                            "Activity bar",
                            [
                                RailItem::new("files", "Explorer", Builtin::Folder),
                                RailItem::new("git", "Source control", Builtin::GitFork).badge(4),
                                RailItem::new("search", "Search", Builtin::Search),
                                RailItem::new("run", "Run and debug", Builtin::Play),
                            ],
                            m.rail_compact.as_str(),
                        )
                        .compact(true)
                        .bottom_items([RailItem::new("prefs", "Settings", Builtin::Settings)])
                        .on_select(|s: &mut App, _, id| st(s).rail_compact = id)
                        .build(cx),
                    )
                    .child(pane(cx, format!("The {} panel", m.rail_compact)).grow(1.0)),
            )
            .code(
                r#"NavigationRail::new("activity", "Activity bar", items, s.view.as_str())
    .compact(true)
    .bottom_items([RailItem::new("prefs", "Settings", Builtin::Settings)])
    .build(cx)"#,
            )
            .note("Compact is a 40 px strip of icons; their names are kept for tools."),
        )
        .build(s, cx)
}

fn site_menu(m: &NavigationState, key: &str) -> HeaderMenu<App> {
    HeaderMenu::new(key, "Main", format!("{key}-bar"))
        .item(NavItem::new("/", "Home"))
        .group(
            NavGroup::new("product", "Product")
                .item(NavItem::new("/product/editor", "Editor").icon(Builtin::Pencil))
                .item(NavItem::new("/product/sync", "Sync").icon(Builtin::Refresh)),
        )
        .group(
            NavGroup::new("resources", "Resources")
                .item(NavItem::new("/docs", "Docs").icon(Builtin::BookOpen))
                .item(NavItem::new("/blog", "Blog").icon(Builtin::PenLine)),
        )
        .item(NavItem::new("/pricing", "Pricing"))
        .path(m.header_path.clone())
        .on_navigate(|s: &mut App, _, href| {
            st(s).header_path = href.to_string();
            say(s, "header-menu", format!("Route: {href}"));
        })
}

pub fn header_menu(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let bar = |key: &str, menu: El<App>, end: El<App>| {
        Card::new()
            .pad(t.spacing.s2)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Text::new("Weft")
                            .size(TypeSize::Md)
                            .ink(TextInk::Strong)
                            .build(cx),
                    )
                    .child(row().grow(1.0).child(menu))
                    .child(end),
            )
            .build(cx)
            .key(format!("{key}-bar"))
    };
    let wide = site_menu(m, "header-menu-wide")
        .bind(&m.header, |s: &mut App| &mut st(s).header)
        .build(cx);
    let narrow = site_menu(m, "header-menu-narrow")
        .collapse_below(10_000.0)
        .footer(
            Button::new("header-menu-cta", "Get started")
                .on_press(|s: &mut App, _| say(s, "header-menu", "Signed up"))
                .build(cx),
        )
        .bind(&m.header_narrow, |s: &mut App| &mut st(s).header_narrow)
        .build(cx);
    DocPage::of("header-menu")
        .example(
            Example::new(
                "header-menu-wide-example",
                "Inline",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(bar(
                        "header-menu-wide",
                        wide,
                        Button::new("header-menu-sign-in", "Sign in")
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Small)
                            .build(cx),
                    ))
                    .child(note(s, cx, "header-menu", "Route: /")),
            )
            .description("On a wide window each link is a ghost button and each group a dropdown of its links.")
            .code(
                r#"HeaderMenu::new("site", "Main", "header")
    .item(NavItem::new("/", "Home"))
    .group(NavGroup::new("product", "Product").item(NavItem::new("/product/editor", "Editor")))
    .item(NavItem::new("/pricing", "Pricing"))
    .path(s.route.clone())
    .bind(&s.header, |s: &mut App| &mut s.header)
    .on_navigate(|s: &mut App, _, href| s.route = href.into())
    .build(cx)"#,
            )
            .note("Links are keyed <key>:<href> and a group's trigger <key>:group:<id>."),
        )
        .example(
            Example::new(
                "header-menu-narrow-example",
                "Behind the menu button",
                bar("header-menu-narrow", narrow, el_gap()),
            )
            .description("Below collapse_below (1024 px by default) a NavIcon opens the links in a panel under the header.")
            .code(
                r#"HeaderMenu::new("site", "Main", "header")
    .collapse_below(1024.0)
    .footer(Button::new("cta", "Get started").build(cx))
    .bind(&s.header, |s: &mut App| &mut s.header)
    .build(cx)"#,
            )
            .note("The button is keyed <key>:toggle and the panel <key>:panel; a link, Escape or a press outside closes it.")
            .note("This demo sets a very wide collapse_below so it shows the narrow form on any window."),
        )
        .build(s, cx)
}

/// An empty end slot for a header bar.
fn el_gap() -> El<App> {
    weft::el()
}

const PATH: [&str; 5] = ["Home", "Projects", "Atlas", "Settings", "Members"];

pub fn breadcrumbs(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    DocPage::of("breadcrumbs")
        .example(
            Example::new(
                "breadcrumbs-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Breadcrumb::new(
                            "breadcrumbs-path",
                            "Breadcrumb",
                            PATH[..m.depth].iter().copied(),
                        )
                        .on_select(|s: &mut App, _, i| {
                            st(s).depth = i + 1;
                            say(s, "breadcrumbs", format!("Back to {}", PATH[i]));
                        })
                        .build(cx),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(
                                Button::new("breadcrumbs-deeper", "Go deeper")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Small)
                                    .icon(Builtin::ArrowDown)
                                    .disabled(m.depth == PATH.len())
                                    .on_press(|s: &mut App, _| {
                                        let d = (st(s).depth + 1).min(PATH.len());
                                        st(s).depth = d;
                                        say(s, "breadcrumbs", format!("Into {}", PATH[d - 1]));
                                    })
                                    .build(cx),
                            )
                            .child(note(s, cx, "breadcrumbs", "At Settings")),
                    ),
            )
            .description("A path of links; the last is where the person is, not a link.")
            .code(
                r#"Breadcrumb::new("path", "Breadcrumb", ["Home", "Projects", "Atlas", "Settings"])
    .on_select(|s: &mut App, _, i| s.depth = i + 1)
    .build(cx)"#,
            )
            .note("Each crumb is keyed <key>:<n>; tools hear the last as the current place.")
            .note("No underline: the crumb under the pointer takes a soft wash instead."),
        )
        .build(s, cx)
}

pub fn pagination(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    DocPage::of("pagination")
        .example(
            Example::new(
                "pagination-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Pagination::new("pagination-demo", m.page, 20)
                            .on_change(|s: &mut App, _, p| {
                                st(s).page = p;
                                say(s, "pagination", format!("Page {p} of 20"));
                            })
                            .build(cx),
                    )
                    .child(note(s, cx, "pagination", "Page 6 of 20")),
            )
            .description("Previous and next, the pages around the current one, and an ellipsis for the rest.")
            .code(
                r#"Pagination::new("pages", s.page, 20)
    .on_change(|s: &mut App, _, page| s.page = page)
    .build(cx)"#,
            )
            .note("Pages count from 1; each is keyed <key>:p<n>."),
        )
        .example(
            Example::new(
                "pagination-siblings",
                "More siblings",
                Pagination::new("pagination-wide", m.page, 20)
                    .siblings(2)
                    .on_change(|s: &mut App, _, p| st(s).page = p)
                    .build(cx),
            )
            .code(r#"Pagination::new("pages", s.page, 20).siblings(2).build(cx)"#)
            .note("siblings is how many pages show on each side of the current one."),
        )
        .example(
            Example::new(
                "pagination-short-example",
                "Few pages, own labels",
                Pagination::new("pagination-short", m.page_small, 5)
                    .labels("Back", "Forward")
                    .on_change(|s: &mut App, _, p| st(s).page_small = p)
                    .build(cx),
            )
            .code(r#"Pagination::new("pages", s.page, 5).labels("Back", "Forward").build(cx)"#),
        )
        .build(s, cx)
}

pub fn tabs(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let sections = ["Overview", "Activity", "Settings"];
    let panel = |key: &str, open: usize, words: &str| {
        Tabs::<App>::panel(key, open.to_string(), pane(cx, words))
    };
    let files = m.files.iter().enumerate().map(|(i, name)| {
        TabItem::new(name.as_str())
            .id(name.as_str())
            .icon(if name.ends_with(".md") {
                Builtin::BookOpen
            } else {
                Builtin::CodeXml
            })
            .pinned(i == 0)
            .closable(i != 0)
    });
    DocPage::of("tabs")
        .example(
            Example::new(
                "tabs-underline",
                "Underline",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Tabs::new("tabs-basic", "Project", sections)
                            .selected(m.tab)
                            .on_select(|s: &mut App, _, i| {
                                st(s).tab = i;
                                say(s, "tabs", format!("Open: {}", ["Overview", "Activity", "Settings"][i]));
                            })
                            .build(cx),
                    )
                    .child(panel(
                        "tabs-basic",
                        m.tab,
                        &format!("What {} shows.", sections[m.tab]),
                    ))
                    .child(note(s, cx, "tabs", "Open: Overview")),
            )
            .description("Left and Right walk the tabs and open the one they reach.")
            .code(
                r#"Tabs::new("project", "Project", ["Overview", "Activity", "Settings"])
    .selected(s.tab)
    .on_select(|s: &mut App, _, i| s.tab = i)
    .build(cx)
Tabs::panel("project", s.tab.to_string(), content)"#,
            )
            .note("A tab is keyed <key>:<id> (its place without an id); Tabs::panel ties the content to it for tools."),
        )
        .example(
            Example::new(
                "tabs-pill-example",
                "Pill",
                Tabs::new(
                    "tabs-pill",
                    "Period",
                    [
                        TabItem::new("Day"),
                        TabItem::new("Week"),
                        TabItem::new("Month"),
                        TabItem::new("Quarter").disabled(true),
                    ],
                )
                .pill()
                .selected(m.tab_pill)
                .on_select(|s: &mut App, _, i| st(s).tab_pill = i)
                .build(cx),
            )
            .code(r#"Tabs::new("period", "Period", [TabItem::new("Day"), TabItem::new("Quarter").disabled(true)]).pill()"#)
            .note("Disabled tabs are skipped by the keys."),
        )
        .example(
            Example::new(
                "tabs-vertical",
                "Vertical",
                row()
                    .w_full()
                    .align(Align::Start)
                    .gap(t.spacing.s3)
                    .child(
                        Tabs::new("tabs-side", "Settings", ["Profile", "Security", "Billing"])
                            .vertical(true)
                            .selected(m.tab_side)
                            .on_select(|s: &mut App, _, i| st(s).tab_side = i)
                            .build(cx),
                    )
                    .child(
                        panel(
                            "tabs-side",
                            m.tab_side,
                            &format!("The {} settings.", ["profile", "security", "billing"][m.tab_side]),
                        )
                        .grow(1.0),
                    ),
            )
            .code(r#"Tabs::new("settings", "Settings", ["Profile", "Security"]).vertical(true)"#)
            .note("Stacked, Up and Down walk them."),
        )
        .example(
            Example::new(
                "tabs-files-example",
                "Closable, pinned and reordered",
                with_note(
                    cx,
                    Tabs::new("tabs-files", "Open files", files)
                    .selected(m.file)
                    .pinned_label("Pinned")
                    .overflow_label("All open files")
                    .bind(&m.files_model, |s: &mut App| &mut s.nav_overlay_status.navigation.files_model)
                    .on_select(|s: &mut App, _, i| st(s).file = i)
                    .on_close(
                        |name| format!("Close {name}"),
                        |s: &mut App, _, i| {
                            let m = st(s);
                            let name = m.files.remove(i);
                            m.file = m.file.min(m.files.len().saturating_sub(1));
                            say(s, "tabs-files", format!("Closed {name}"));
                        },
                    )
                    .on_move(|s: &mut App, from, to| {
                        let files = &mut st(s).files;
                        let f = files.remove(from);
                        files.insert(to.min(files.len()), f);
                    })
                    .build(cx)
                    .w(stage_w(cx, 420.0)),
                    note(s, cx, "tabs-files", "Nothing closed yet"),
                ),
            )
            .description("Tabs with icons that close, a pinned one, drag or Alt and the arrows to reorder, and a menu when they overflow.")
            .code(
                r#"Tabs::new("files", "Open files", files.iter().map(|f| TabItem::new(f).id(f).closable(true)))
    .selected(s.file)
    .bind(&s.tabs, |s: &mut App| &mut s.tabs)
    .on_close(|name| format!("Close {name}"), |s: &mut App, _, i| { s.files.remove(i); })
    .on_move(|s: &mut App, from, to| s.files.swap(from, to))
    .build(cx)"#,
            )
            .note("A close button is keyed <tab>:close."),
        )
        .example(
            Example::new(
                "tabs-variants",
                "Enclosed, soft, solid & boxed",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .children(
                        [
                            ("enclosed", TabsVariant::Enclosed),
                            ("soft", TabsVariant::Soft),
                            ("solid", TabsVariant::Solid),
                            ("boxed", TabsVariant::Boxed),
                        ]
                        .into_iter()
                        .map(|(id, variant)| {
                            Tabs::new(
                                format!("tabs-var-{id}"),
                                id,
                                [
                                    TabItem::new("Overview").icon(Builtin::Home),
                                    TabItem::new("Issues").badge(4),
                                    TabItem::new("Settings"),
                                ],
                            )
                            .variant(variant)
                            .selected(m.tab)
                            .on_select(|s: &mut App, _, i| st(s).tab = i)
                            .build(cx)
                        }),
                    ),
            )
            .description("Additional tab variants: Enclosed folder tabs, Soft tinted wash, Solid accent pill, and Boxed outline.")
            .code(r#"Tabs::new("v", "Views", items).variant(TabsVariant::Soft).build(cx)"#),
        )
        .build(s, cx)
}

pub fn page_tabs(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let ranges = ["day", "week", "month"];
    let pending = m.slow_tabs.pending().map(str::to_string);
    DocPage::of("page-tabs")
        .example(
            Example::new(
                "page-tabs-basic",
                "Links",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        PageTabs::new("page-tabs-project", "Project views")
                            .tabs(vec![
                                PageTab::new("/project/overview", "Overview").icon(Builtin::Home),
                                PageTab::new("/project/issues", "Issues")
                                    .icon(Builtin::Bug)
                                    .badge(12),
                                PageTab::new("/project/settings", "Settings").icon(Builtin::Settings),
                                PageTab::new("/project/archive", "Archive").disabled(true),
                            ])
                            .value(m.route.clone())
                            .on_select(|s: &mut App, _, href| {
                                st(s).route = href.to_string();
                                say(s, "page-tabs", format!("Route: {href}"));
                            })
                            .build(cx),
                    )
                    .child(note(s, cx, "page-tabs", "Route: /project/overview")),
            )
            .description("One page per tab: the selection is read from the route.")
            .code(
                r#"PageTabs::new("views", "Project views")
    .tabs(vec![
        PageTab::new("/project/overview", "Overview").icon(Builtin::Home),
        PageTab::new("/project/issues", "Issues").badge(12),
    ])
    .value(s.route.clone())
    .on_select(|s: &mut App, _, href| s.go(href))
    .build(cx)"#,
            )
            .note("Each tab is a link keyed <key>:<n>; tools hear the one showing as the current page."),
        )
        .example(
            Example::new(
                "page-tabs-slow",
                "A slow route",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        PageTabs::new("page-tabs-range", "Report range")
                            .look(PageTabsLook::Segmented)
                            .size(ButtonSize::Small)
                            .tabs(
                                ranges
                                    .iter()
                                    .map(|r| {
                                        PageTab::new(format!("/report?range={r}"), {
                                            let mut c = r.chars();
                                            c.next().map_or(String::new(), |f| {
                                                f.to_uppercase().chain(c).collect()
                                            })
                                        })
                                    })
                                    .collect(),
                            )
                            .value(m.slow_route.clone())
                            .bind(&m.slow_tabs, |s: &mut App| &mut st(s).slow_tabs)
                            .on_select(|s: &mut App, _, href| {
                                say(s, "page-tabs-slow", format!("Loading {href}"))
                            })
                            .build(cx),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(
                                Button::new("page-tabs-arrive", "Page arrived")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Small)
                                    .disabled(pending.is_none())
                                    .on_press(|s: &mut App, _| {
                                        let m = st(s);
                                        if let Some(p) = m.slow_tabs.pending() {
                                            m.slow_route = p.to_string();
                                        }
                                        m.slow_tabs.settle();
                                        let words = format!("Showing {}", st(s).slow_route);
                                        say(s, "page-tabs-slow", words);
                                    })
                                    .build(cx),
                            )
                            .child(note(s, cx, "page-tabs-slow", "Showing /report?range=week")),
                    ),
            )
            .description("A pressed tab is selected at once, and the row is busy until the route reaches it.")
            .code(
                r#"PageTabs::new("range", "Report range")
    .look(PageTabsLook::Segmented)
    .tabs(ranges)
    .value(s.route.clone())
    .bind(&s.tabs, |s: &mut App| &mut s.tabs)
    .on_select(|s: &mut App, a, href| s.load(a, href))
    .build(cx)
// When the page lands: s.route = href; s.tabs.settle();"#,
            ),
        )
        .example(
            Example::new(
                "page-tabs-looks",
                "Underline, pill & rail looks",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        PageTabs::new("page-tabs-underline", "Underline views")
                            .look(PageTabsLook::Underline)
                            .tabs(vec![
                                PageTab::new("/project/overview", "Overview"),
                                PageTab::new("/project/issues", "Issues").badge(5),
                                PageTab::new("/project/settings", "Settings"),
                            ])
                            .value(m.route.clone())
                            .on_select(|s: &mut App, _, href| st(s).route = href.to_string())
                            .build(cx),
                    )
                    .child(
                        PageTabs::new("page-tabs-pill", "Pill views")
                            .look(PageTabsLook::Pill)
                            .tabs(vec![
                                PageTab::new("/project/overview", "Overview"),
                                PageTab::new("/project/issues", "Issues"),
                                PageTab::new("/project/settings", "Settings"),
                            ])
                            .value(m.route.clone())
                            .on_select(|s: &mut App, _, href| st(s).route = href.to_string())
                            .build(cx),
                    )
                    .child(
                        PageTabs::new("page-tabs-rail", "Rail views")
                            .look(PageTabsLook::Rail)
                            .tabs(vec![
                                PageTab::new("/project/overview", "Overview").icon(Builtin::Home),
                                PageTab::new("/project/issues", "Issues").icon(Builtin::Bug),
                                PageTab::new("/project/settings", "Settings").icon(Builtin::Settings),
                            ])
                            .value(m.route.clone())
                            .on_select(|s: &mut App, _, href| st(s).route = href.to_string())
                            .build(cx)
                            .w(200.0),
                    ),
            )
            .description("PageTabs also renders as underlined route tabs, capsule pills, or a vertical rail.")
            .code(r#"PageTabs::new("v", "Views").look(PageTabsLook::Underline).tabs(tabs).value(route).build(cx)"#),
        )
        .build(s, cx)
}

pub fn tab_bar(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let more = ["Settings", "Help", "Sign out"].map(|name| {
        OptionRow::new(
            format!("tab-bar-more-{}", name.to_lowercase().replace(' ', "-")),
            name,
        )
        .standalone(true)
        .on_press(move |s: &mut App, _| {
            st(s).bar_more = false;
            say(s, "tab-bar", format!("More: {name}"));
        })
        .build(cx)
    });
    let bar = TabBar::new("tab-bar-phone", "Main")
        .item(TabBarItem::new("/home", "Home", Builtin::Home))
        .item(TabBarItem::new("/search", "Search", Builtin::Search))
        .item(
            TabBarItem::new("/inbox", "Inbox", Builtin::Inbox)
                .badge(TabBadge::Count(3), "Inbox, 3 unread"),
        )
        .item(
            TabBarItem::new("/activity", "Activity", Builtin::Bell)
                .badge(TabBadge::Dot, "Activity, new"),
        )
        .selected(m.bar_tab.clone())
        .show_below(None)
        .on_navigate(|s: &mut App, _, href| {
            st(s).bar_tab = href.to_string();
            say(s, "tab-bar", format!("Route: {href}"));
        })
        .more(
            "More",
            m.bar_more,
            |s: &mut App, open| st(s).bar_more = open,
            more,
        )
        .build(cx);
    DocPage::of("tab-bar")
        .example(
            Example::new(
                "tab-bar-basic",
                "On a phone",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Card::new()
                            .pad(0.0)
                            .child(
                                col()
                                    .w_full()
                                    .child(
                                        col()
                                            .w_full()
                                            .h(200.0)
                                            .pad(t.spacing.s4)
                                            .child(
                                                Text::new(format!("The page of {}", m.bar_tab))
                                                    .ink(TextInk::Muted)
                                                    .build(cx),
                                            ),
                                    )
                                    .child(bar),
                            )
                            .build(cx)
                            .w(stage_w(cx, 390.0)),
                    )
                    .child(note(s, cx, "tab-bar", "Route: /home")),
            )
            .description("The places people go most, in thumb reach; More opens a sheet of the rest.")
            .code(
                r#"TabBar::new("tabs", "Main")
    .item(TabBarItem::new("/home", "Home", Builtin::Home))
    .item(TabBarItem::new("/inbox", "Inbox", Builtin::Inbox).badge(TabBadge::Count(3), "Inbox, 3 unread"))
    .item(TabBarItem::new("/activity", "Activity", Builtin::Bell).badge(TabBadge::Dot, "Activity, new"))
    .selected(s.route.clone())
    .on_navigate(|s: &mut App, _, href| s.route = href.into())
    .more("More", s.more_open, |s: &mut App, open| s.more_open = open, [nav])
    .build(cx)"#,
            )
            .note("It shows at and below show_below (768 px by default); this demo passes None so it always shows.")
            .note("Tabs are keyed <key>:<n>, the More tab <key>:more and its sheet <key>:sheet."),
        )
        .build(s, cx)
}

pub fn tab_groups(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let tabs = m.group_tabs.iter().map(|(name, group)| {
        let tab = GroupedTab::new(*name, *name).icon(if name.ends_with(".md") {
            Builtin::BookOpen
        } else {
            Builtin::CodeXml
        });
        match group {
            Some(g) => tab.group(*g),
            None => tab,
        }
    });
    DocPage::of("tab-groups")
        .example(
            Example::new(
                "tab-groups-basic",
                "Basic",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        TabGroups::new(
                            "tab-groups-editor",
                            [
                                TabGroupSpec::new("core", "Core", Tone::Success, m.group_folded[0]),
                                TabGroupSpec::new("kit", "Kit", Tone::Warning, m.group_folded[1]),
                            ],
                            tabs,
                            m.group_tab.as_str(),
                        )
                        .on_select(|s: &mut App, _, id| {
                            say(s, "tab-groups", format!("Open: {id}"));
                            st(s).group_tab = id;
                        })
                        .on_toggle_group(|s: &mut App, _, id| {
                            let i = usize::from(id == "kit");
                            st(s).group_folded[i] = !st(s).group_folded[i];
                            let folded = st(s).group_folded[i];
                            say(s, "tab-groups", format!("{id} {}", if folded { "folded" } else { "unfolded" }));
                        })
                        .on_close(|s: &mut App, _, id| {
                            let m = st(s);
                            m.group_tabs.retain(|(name, _)| *name != id);
                            if m.group_tab == id {
                                m.group_tab = m.group_tabs.first().map_or(String::new(), |(n, _)| n.to_string());
                            }
                            say(s, "tab-groups", format!("Closed {id}"));
                        })
                        .build(cx),
                    )
                    .child(note(s, cx, "tab-groups", "Open: layout.rs")),
            )
            .description("Colour-coded groups, each one header and its tabs over one continuous line, beside tabs of no group. A group folds into its header.")
            .code(
                r#"TabGroups::new(
    "editor",
    [TabGroupSpec::new("core", "Core", Tone::Success, s.core_folded)],
    [GroupedTab::new("paint.rs", "paint.rs").group("core"), GroupedTab::new("README.md", "README.md")],
    s.open.as_str(),
)
.on_select(|s: &mut App, _, id| s.open = id)
.on_toggle_group(|s: &mut App, _, id| s.fold(&id))
.on_close(|s: &mut App, _, id| s.close(&id))
.build(cx)"#,
            )
            .note("Tabs are keyed <key>:t:<id>, their close buttons <key>:x:<id> and group headers <key>:grp:<id>.")
            .note("A group folds along the strip: it eases to its header's width, its tabs fade under it, and what follows slides with it."),
        )
        .build(s, cx)
}

const STEPS: [(&str, &str); 4] = [
    ("Account", "Email and password"),
    ("Team", "Invite people"),
    ("Plan", "Pick a plan"),
    ("Done", "Start building"),
];

pub fn steps(s: &App, cx: &Cx) -> El<App> {
    let m = model(s);
    let t = cx.theme();
    let items = STEPS.iter().enumerate().map(|(i, (title, words))| {
        let state = if i < m.step {
            StepState::Done
        } else if i == m.step {
            StepState::Current
        } else {
            StepState::Upcoming
        };
        StepItem::new(*title, state).caption(*words)
    });
    let go = |s: &mut App, to: usize| {
        st(s).step = to;
        say(s, "steps", format!("Step {} of 4: {}", to + 1, STEPS[to].0));
    };
    DocPage::of("steps")
        .example(
            Example::new(
                "steps-basic",
                "A wizard",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Steps::new("steps-signup", items)
                            .on_select(move |s: &mut App, _, i| {
                                if i <= st(s).step {
                                    go(s, i);
                                }
                            })
                            .build(cx),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .child(
                                Button::new("steps-back", "Back")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Small)
                                    .disabled(m.step == 0)
                                    .on_press(move |s: &mut App, _| {
                                        let to = st(s).step.saturating_sub(1);
                                        go(s, to);
                                    })
                                    .build(cx),
                            )
                            .child(
                                Button::new("steps-next", "Next")
                                    .size(ButtonSize::Small)
                                    .disabled(m.step + 1 == STEPS.len())
                                    .on_press(move |s: &mut App, _| {
                                        let to = (st(s).step + 1).min(STEPS.len() - 1);
                                        go(s, to);
                                    })
                                    .build(cx),
                            )
                            .child(note(s, cx, "steps", "Step 2 of 4: Team")),
                    ),
            )
            .description("Press Next: the track fills to the next step, the done step's ring fills as its check draws in, and the halo slides on. Done steps can be revisited.")
            .code(
                r#"Steps::new("signup", [
    StepItem::new("Account", StepState::Done).caption("Email and password"),
    StepItem::new("Team", StepState::Current).caption("Invite people"),
    StepItem::new("Plan", StepState::Upcoming),
])
.on_select(|s: &mut App, _, i| if i <= s.step { s.step = i })
.build(cx)"#,
            )
            .note("Each step is keyed <key>:st<n>; without on_select the steps only show progress."),
        )
        .example(
            Example::new(
                "steps-static",
                "Progress only",
                col()
                    .w_full()
                    .gap(t.spacing.s1)
                    .child(caption(cx, "Steps<()> with no handler"))
                    .child(
                        Steps::<App>::new(
                            "steps-deploy",
                            [
                                StepItem::new("Build", StepState::Done),
                                StepItem::new("Test", StepState::Done),
                                StepItem::new("Deploy", StepState::Current),
                            ],
                        )
                        .build(cx),
                    ),
            )
            .code(r#"Steps::new("deploy", [StepItem::new("Build", StepState::Done), StepItem::new("Deploy", StepState::Current)]).build(cx)"#),
        )
        .build(s, cx)
}
