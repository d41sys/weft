//! The gallery: a doc page for each component of the kit, then a page for each thing the engine
//! does by itself (the group Engine), in a sidebar with a search over the catalog and the theme
//! in the top bar. In a narrow window the sidebar is a drawer that a menu button in the top bar
//! opens.
//!
//! ```text
//! cargo run -p weft-gallery                                     # a window
//! cargo run -p weft-gallery -- --page select                    # opens on a page
//! cargo run -p weft-gallery -- --page color --snap out.png --size 1100x900 [--dark]
//! cargo run -p weft-gallery -- --script gallery/scripts/foundation_layout-basics.weft
//! ```
//!
//! `--page <id>` opens the page of a catalog entry (see `catalog.rs`); every other argument is
//! weft's own (`Args`). In a browser `#<id>` after the page's address does the same, and the
//! browser's Back and Forward go from page to page.
//!
//! In a window the Map page fetches OpenStreetMap tiles past the bundled zooms 0 to 2, into
//! `weft-kit-gallery/tiles` in the person's cache directory (`~/Library/Caches` on macOS, else
//! `$XDG_CACHE_HOME` or `~/.cache`); in a browser, into the browser's own cache. A script, a
//! snapshot or a tree run stays off the network, so its pictures never depend on it.
//! `WEFT_GALLERY_OFFLINE=1` keeps a window offline too; `WEFT_GALLERY_ONLINE=1` lets a run
//! with no window fetch (and show the tiles already cached).

#![forbid(unsafe_code)]

mod catalog;
mod doc;
#[cfg(test)]
mod feel;
#[cfg(test)]
mod looks;
mod pages;
#[cfg(test)]
mod perf;

use std::path::PathBuf;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Args, Builtin, Cx, El, Runtime, SchemeChoice, Shortcuts, WheelSettings, app_folder,
    col, el, page_address, row,
};
use weft_kit::{
    Card, CardStyle, Edge, Heading, IconButton, Nav, NavDensity, NavGroup, NavIcon, NavItem,
    NavModel, Route, Router, SearchBar, Sheet, StyleOverlay, StylePanel, StyleSettings, Text,
    TextInk, ThemeSwitcher, TypeSize,
};

use catalog::{ENTRIES, Entry, Group};

/// What the gallery keeps: the route, the sidebar, the theme, the doc pages' own state, and
/// the state of each directory of pages (one field each, owned by that directory).
pub(crate) struct App {
    pub router: Router<&'static Entry>,
    pub search: String,
    pub nav: NavModel,
    pub style: StyleSettings,
    /// The file `style` is kept in between launches; `None` with no window.
    style_file: Option<PathBuf>,
    pub style_open: bool,
    /// Whether the sidebar's drawer is open, in a narrow window.
    pub nav_open: bool,
    /// Plays page-switch slip transitions in interactive windows (off in deterministic headless runs).
    pub animate_pages: bool,
    /// Says how many components there are, in a window. A picture does not: each component added
    /// would change every one of them.
    pub counts: bool,
    pub docs: doc::DocState,
    pub foundation_layout: pages::foundation_layout::State,
    pub nav_overlay_status: pages::nav_overlay_status::State,
    pub library: pages::library::State,
    pub motion_effects_theming: pages::motion_effects_theming::State,
    pub forms_data: pages::forms_data::State,
    pub modules_blocks: pages::modules_blocks::State,
    pub engine: pages::engine::State,
}

/// The names of the gradients in the style panels, in the order of `GradientColor::ALL`.
pub const GRADIENTS: [&str; 10] = [
    "None", "Accent", "Sunset", "Ember", "Candy", "Grape", "Ocean", "Aurora", "Forest", "Spring",
];

impl App {
    fn new(home: &'static Entry) -> App {
        App {
            router: Router::new(home).scheme(SCHEME),
            search: String::new(),
            nav: NavModel::new(),
            style: StyleSettings::default(),
            style_file: None,
            style_open: false,
            nav_open: false,
            animate_pages: false,
            counts: false,
            docs: doc::DocState::default(),
            foundation_layout: Default::default(),
            nav_overlay_status: Default::default(),
            library: Default::default(),
            motion_effects_theming: Default::default(),
            forms_data: Default::default(),
            modules_blocks: Default::default(),
            engine: Default::default(),
        }
    }

    /// Starts with the style kept in `file`, and keeps it there from now on.
    fn keep_style_in(&mut self, file: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            self.style = StyleSettings::read(&text);
        }
        self.style_file = Some(file);
    }

    /// Writes the style down for the next launch. It is called wherever the style changes.
    pub fn keep_style(&mut self, _: &mut Act) {
        let Some(file) = &self.style_file else { return };
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(file, self.style.to_string()));
        if let Err(e) = written {
            eprintln!("weft gallery: cannot write {}: {e}", file.display());
        }
    }

    /// The person chose light, dark or the system's.
    pub fn set_scheme(&mut self, a: &mut Act, scheme: SchemeChoice) {
        self.style.scheme = scheme;
        self.keep_style(a);
    }

    /// Shows `entry`'s page from its top.
    fn go(&mut self, entry: &'static Entry, a: &mut Act) {
        if self.router.push(entry) {
            a.show_address(entry.id);
            a.scroll_into_view("content-top");
        }
    }

    /// Shows the page the browser's address names, from its top.
    fn arrive(&mut self, a: &mut Act, name: &str) {
        if self.router.push(addressed(name)) {
            self.nav_open = false;
            a.scroll_into_view("content-top");
        } else {
            a.view_unchanged();
        }
    }

    /// Back a page, shown from its top; `false` when there is none. In a browser the history is
    /// the browser's: it goes back, and `arrive` shows the page.
    fn back(&mut self, a: &mut Act) -> bool {
        if page_address().is_some() {
            a.travel(-1);
            return true;
        }
        let moved = self.router.back();
        if moved {
            a.scroll_into_view("content-top");
        }
        moved
    }

    /// Forward a page, as [`App::back`].
    fn forward(&mut self, a: &mut Act) -> bool {
        if page_address().is_some() {
            a.travel(1);
            return true;
        }
        let moved = self.router.forward();
        if moved {
            a.scroll_into_view("content-top");
        }
        moved
    }
}

const SIDEBAR_W: f32 = 248.0;
/// Below this window width the sidebar is a drawer, so the pages keep their room.
const NARROW_W: f32 = 760.0;

/// Whether the window is too narrow for the sidebar beside the page.
fn narrow(cx: &Cx) -> bool {
    cx.size().0 < NARROW_W
}

/// The catalog's links, filtered by the search; a link closes the drawer it is in.
fn nav_list(s: &App, cx: &Cx) -> El<App> {
    let query = s.search.trim();
    let current = *s.router.current();
    let mut nav = Nav::new("nav", "Components")
        .density(NavDensity::Compact)
        .path(current.path())
        .on_navigate(|s: &mut App, a, href| {
            s.nav_open = false;
            if let Some(entry) = <&Entry as Route>::parse(href) {
                s.go(entry, a);
            }
        });
    // While searching every group with a match is open; otherwise the person's choice holds.
    if query.is_empty() {
        nav = nav.bind(&s.nav, |s: &mut App| &mut s.nav);
    }
    let mut found = 0;
    for g in Group::ALL {
        let mut group = NavGroup::new(g.slug(), g.title())
            .default_open(!query.is_empty() || g == current.group);
        let mut any = false;
        for e in ENTRIES.iter().filter(|e| e.group == g && e.matches(query)) {
            group = group.item(NavItem::new(e.path(), e.title));
            any = true;
            found += 1;
        }
        if any {
            nav = nav.group(group);
        }
    }
    if found == 0 {
        Text::new("No component matches.")
            .ink(TextInk::Muted)
            .build(cx)
            .key("nav-empty")
    } else {
        nav.build(cx)
    }
}

fn search(s: &App, cx: &Cx) -> El<App> {
    SearchBar::new("search", "Search components", s.search.clone())
        .placeholder("Search components")
        .on_change(|s: &mut App, _, q| s.search = q)
        .on_clear(|s: &mut App, _| s.search.clear())
        .build(cx)
        .shrink(0.0)
}

/// How many components of the kit there are pages for: those of the engine are not among them.
fn count_label(s: &App) -> String {
    if !s.counts {
        return "Components".to_string();
    }
    let components = ENTRIES.iter().filter(|e| e.group != Group::Engine).count();
    format!("{components} components")
}

fn sidebar(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(CardStyle::Panel)
        .pad(t.spacing.s2)
        .child(
            col()
                .shrink(0.0)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .gap(2.0)
                .child(Heading::new("weft").size(TypeSize::Lg).build(cx))
                .child(
                    Text::new(count_label(s))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
        )
        .child(search(s, cx))
        .child(
            col()
                .key("nav-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll_y()
                .smooth_scroll()
                .overscroll_bounce()
                .hide_bar_y()
                .child(nav_list(s, cx)),
        )
        .build(cx)
        .w(SIDEBAR_W)
        .shrink(0.0)
        .h_full()
}

/// The sidebar of a narrow window: a sheet from the leading edge over a scrim, closed by a
/// link, Escape, its close button or a press outside it.
fn nav_drawer(s: &App, cx: &Cx) -> [El<App>; 2] {
    let w = cx.size().0;
    Sheet::new("nav-drawer", "weft", Edge::Left)
        .description(count_label(s))
        .close_label("Close")
        .size((w - 48.0).min(SIDEBAR_W + 32.0))
        .scroll_body(true)
        .initial_focus("search:input")
        .child(search(s, cx))
        .child(nav_list(s, cx))
        .on_dismiss(|s: &mut App, _| s.nav_open = false)
        .build(cx)
}

fn top_bar(s: &App, entry: &'static Entry, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let compact = cx.size().0 < 380.0;
    let mut bar = row()
        .key("top-bar")
        .w_full()
        .min_w(0.0)
        .align(Align::Center)
        .gap(t.spacing.s2);
    if narrow(cx) {
        bar = bar.child(
            NavIcon::new("nav-toggle", "Components")
                .active(s.nav_open)
                .on_press(|s: &mut App, open| s.nav_open = open)
                .build(cx),
        );
    }
    let heading = if compact {
        entry.title.to_string()
    } else {
        format!("{} / {}", entry.group.title(), entry.title)
    };
    bar.child(
        Text::new(heading)
            .ink(TextInk::Muted)
            .build(cx)
            .key("top-bar-title")
            .min_w(0.0)
            .grow(1.0),
    )
    .child(
        ThemeSwitcher::new(
            "theme",
            "Appearance",
            ["Light", "Dark", "System"],
            s.style.scheme,
        )
        .on_change(App::set_scheme)
        .build(cx),
    )
    .child(
        IconButton::new("style-toggle", "Style", Builtin::Settings)
            .selected(s.style_open)
            .on_press(|s: &mut App, _| s.style_open = !s.style_open)
            .build(cx),
    )
}

/// The page of `entry` in the room under the top bar. The room scrolls, unless the page takes its
/// height and scrolls inside itself.
fn page_room(entry: &'static Entry, s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let mut page = pages::page(entry, s, cx);
    if s.animate_pages {
        page = page.enter(Transition::fade(Motion::spring_bouncy(0.22, 0.0)).offset(0.0, 8.0));
    }
    let padded = col().w_full().pad_xy(t.spacing.s2, t.spacing.s2);
    if pages::engine::fills(entry.id) {
        return padded.grow(1.0).h(0.0).child(page);
    }
    col()
        .key("content-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll_y()
        .smooth_scroll()
        .overscroll_bounce()
        .child(el().key("content-top").w_full().h(0.0))
        .child(padded.child(page))
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let entry = *s.router.current();
    let content = col()
        .key("content")
        .w(0.0)
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .gap(t.spacing.s3)
        .child(top_bar(s, entry, cx))
        .child(page_room(entry, s, cx));
    let narrow = narrow(cx);
    let compact = cx.size().0 < 380.0;
    let pad = if compact { 8.0 } else { 12.0 };
    let mut root = row()
        .fill(t.colors.page)
        .pad(pad)
        .gap(pad)
        .children((!narrow).then(|| sidebar(s, cx)))
        .child(content)
        .children(pages::overlays(entry, s, cx));
    if narrow && s.nav_open {
        root = root.children(nav_drawer(s, cx));
    }
    if s.style_open {
        let panel = StylePanel::new("style-panel", "Style", &s.style, |s: &mut App| &mut s.style)
            .gradient_labels("Gradient", GRADIENTS)
            .shape_labels("Control shape", ["Default", "Pill", "Not pill"])
            .loop_labels("Spinners and loops", ["60 fps", "Match display"])
            .on_change(App::keep_style);
        root = root.children(
            StyleOverlay::new("style", "Style", panel)
                .close_label("Close")
                .on_dismiss(|s: &mut App, _| s.style_open = false)
                .build(cx),
        );
    }
    root
}

/// The entry the page's address names, or the first one when it names none.
fn addressed(name: &str) -> &'static Entry {
    catalog::find(name).unwrap_or_else(catalog::home)
}

/// Takes `--page <id>` out of the arguments: the entry the gallery opens on. A browser gives no
/// arguments, and the page's address names the entry.
fn page_arg(args: &mut Vec<String>) -> Result<&'static Entry, String> {
    let Some(at) = args.iter().position(|a| a == "--page") else {
        return Ok(addressed(&page_address().unwrap_or_default()));
    };
    args.remove(at);
    if at >= args.len() {
        return Err("--page needs a value".to_string());
    }
    let id = args.remove(at);
    catalog::find(&id).ok_or_else(|| format!("--page: no catalog entry `{id}`"))
}

/// The link scheme of the gallery: `weft-gallery://lists/table` shows a page.
const SCHEME: &str = "weft-gallery";

/// Counts what the heap holds, so a trace of the gallery can say what the process keeps.
#[global_allocator]
static ALLOC: weft::CountingAlloc = weft::CountingAlloc;

fn main() -> Result<(), String> {
    let mut raw: Vec<String> = std::env::args().skip(1).collect();
    let home = page_arg(&mut raw)?;
    let args = Args::parse(raw)?;
    let online = online(&args);
    let mut app = App::new(home);
    // A chord of the system, one running copy, the links of the app, the slip from page to page
    // and the number of components are for a window, not for a script or a picture.
    let windowed = !args.headless();
    app.animate_pages = windowed;
    app.counts = windowed;
    if windowed && let Some(folder) = app_folder("weft-gallery") {
        app.keep_style_in(folder.join("style.txt"));
    }
    args.launch_with("weft gallery", (1100.0, 900.0), app, view, move |rt| {
        setup(rt, online);
        if windowed {
            rt.update(|s, a| s.style.install(a));
            pages::engine::hotkey(rt);
            one_copy(rt);
        }
    })
}

/// A second launch hands its links and files to the running copy, whose Files page lists them.
fn one_copy(rt: &mut Runtime<App>) {
    rt.single_instance();
    // A copy that is not in its bundle on macOS has no Info.plist to claim the scheme with; its
    // links still reach it from the arguments of a launch.
    if let Err(e) = rt.claim_scheme(SCHEME) {
        eprintln!("weft gallery: the system was not told of {SCHEME} links: {e}");
    }
}

/// Whether the gallery may reach the network: in a window, unless `WEFT_GALLERY_OFFLINE=1`;
/// with no window, only with `WEFT_GALLERY_ONLINE=1`.
fn online(args: &Args) -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| v == "1");
    !set("WEFT_GALLERY_OFFLINE") && (!args.headless() || set("WEFT_GALLERY_ONLINE"))
}

/// The routes (deep links, back and forward) and what each directory of pages adds.
fn setup(rt: &mut Runtime<App>, online: bool) {
    rt.set_wheel(WheelSettings {
        glide: true,
        ..WheelSettings::default()
    });
    let follow = Router::open_handler(|s: &mut App| &mut s.router);
    rt.on_open(move |s, a, target| {
        pages::engine::opened(s, target);
        follow(s, a, target);
    });
    rt.on_address(App::arrive);
    rt.on_back(App::back);
    rt.on_forward(App::forward);
    let keys = Shortcuts::new()
        .bind("mod+[", "back", |s: &mut App, a| {
            s.back(a);
        })
        .bind("mod+]", "forward", |s: &mut App, a| {
            s.forward(a);
        });
    rt.set_shortcuts(pages::shortcuts(keys));
    pages::setup(rt, online);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys in `node` and under it, in tree order.
    fn keys<'a>(node: &'a serde_json::Value, out: &mut Vec<&'a str>) {
        if let Some(k) = node.get("key").and_then(|k| k.as_str()) {
            out.push(k);
        }
        for child in node
            .get("children")
            .and_then(|c| c.as_array())
            .into_iter()
            .flatten()
        {
            keys(child, out);
        }
    }

    /// A page and the browser's address of it say the same, whichever of them changes.
    #[test]
    fn the_address_of_a_page_shows_it() {
        let app = App::new(catalog::home());
        let mut rt = Runtime::new(app, view, (500.0, 900.0), 1.0, false);
        setup(&mut rt, false);
        let card = catalog::find("metric-card").unwrap();
        rt.update(|s, a| s.go(card, a));
        assert_eq!(rt.shown_address(), Some("metric-card"));

        rt.update(|s, _| s.nav_open = true);
        rt.open_address("dot-globe");
        rt.frame();
        assert_eq!(rt.state().router.current().id, "dot-globe");
        assert!(!rt.state().nav_open, "the drawer is not left over the page");

        for nowhere in ["", "no-such-page"] {
            rt.open_address(nowhere);
            rt.frame();
            assert_eq!(rt.state().router.current().id, catalog::home().id);
        }
        assert_eq!(rt.shown_address(), Some("metric-card"), "not written back");
    }

    /// Every catalog entry has a page, and every page builds and lays out without panicking,
    /// in light and in dark, with no key twice in its tree: a script finds the first element of
    /// a key, so a second one would make its checks measure the wrong element.
    #[test]
    fn every_entry_has_a_page() {
        let mut twice = Vec::new();
        for entry in ENTRIES.iter() {
            for dark in [false, true] {
                let mut rt = Runtime::new(App::new(entry), view, (1100.0, 900.0), 1.0, dark);
                setup(&mut rt, false);
                rt.frame();
                if dark {
                    continue;
                }
                let tree = rt.tree();
                let mut all = Vec::new();
                keys(&tree, &mut all);
                all.sort_unstable();
                for pair in all.windows(2) {
                    let dup = (entry.id, pair[0].to_string());
                    if pair[0] == pair[1] && twice.last() != Some(&dup) {
                        twice.push(dup);
                    }
                }
            }
        }
        assert!(twice.is_empty(), "keys found twice on a page: {twice:?}");
    }
}
