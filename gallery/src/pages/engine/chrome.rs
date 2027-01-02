//! The chrome window of the gallery: a window whose content runs under the title bar, with a
//! sidebar of the system's material and a title bar the app draws, with tabs on it: a tab is
//! dragged to another place, the rest of the bar moves the window. It opens from the Files page;
//! the page also shows the same frame in a box, with the three window buttons drawn where the
//! system puts its own, since a picture of a window has none.

use weft::{Align, Color, Cx, El, Inset, Material, Window, col, el, row, text};
use weft_kit::{TabItem, Tabs, TabsVariant};

/// What the chrome window keeps: its tabs in their order, and which is open.
pub struct Chrome {
    tabs: Vec<&'static str>,
    open: usize,
}

impl Default for Chrome {
    fn default() -> Chrome {
        Chrome {
            tabs: vec!["Notes", "Photos", "Mail"],
            open: 0,
        }
    }
}

impl Chrome {
    /// Puts a tab at another place; the open tab stays open.
    fn move_tab(&mut self, from: usize, to: usize) {
        let open = self.tabs[self.open];
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.open = self.tabs.iter().position(|t| *t == open).unwrap_or(0);
    }
}

/// A window of the system's colours, of the state `chrome` that `get` finds in the app's: the
/// traffic lights are drawn for the preview only.
pub fn frame<S: 'static>(
    cx: &Cx,
    chrome: &Chrome,
    get: fn(&mut S) -> &mut Chrome,
    inset: Inset,
    lights: bool,
    size: (f32, f32),
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    // In a small window the sidebar is as wide as the lights and its words need, and the tabs
    // have the whole title bar, which they scroll in.
    let small = size.0 < 400.0;
    let side_w = if small { 104.0 } else { 150.0 };
    // As high as the system's title bar, and as the tabs.
    let bar_h = inset.height.max(32.0);
    // The sidebar is a material under the title bar's height too, so the buttons float over it.
    let mut sidebar = col()
        .key("chrome-sidebar")
        .w(side_w)
        .shrink(0.0)
        .pad_xy(t.spacing.s3, 0.0)
        .gap(t.spacing.s2)
        .material(Material::Sidebar);
    // The room of the title bar: the buttons of the system float in it, and what they leave
    // moves the window.
    let mut room = row()
        .key("chrome-lights")
        .titlebar()
        .h(bar_h)
        .gap(8.0)
        .align(Align::Center);
    if lights {
        room = room
            .child(dot(Color::rgba8(255, 95, 87, 255)))
            .child(dot(Color::rgba8(254, 188, 46, 255)))
            .child(dot(Color::rgba8(40, 200, 64, 255)));
    }
    sidebar = sidebar.child(room);
    for item in ["Inbox", "Drafts", "Sent"] {
        sidebar = sidebar.child(text(item).font_size(t.text.sm.size).color(c.text_body));
    }
    let tabs = Tabs::new(
        "chrome-tabs",
        "Open tabs",
        chrome.tabs.iter().map(|name| TabItem::new(*name).id(*name)),
    )
    .variant(TabsVariant::Soft)
    .selected(chrome.open)
    .on_select(move |s, _, i| get(s).open = i)
    .on_move(move |s, from, to| get(s).move_tab(from, to))
    .build(cx);
    let titlebar = row()
        .key("chrome-titlebar")
        .titlebar()
        .h(bar_h)
        .align(Align::Center)
        .gap(t.spacing.s4)
        // As far from the sidebar as an open tab is from the top.
        .pad_xy(t.spacing.s1, 0.0);
    let titlebar = if small {
        titlebar.child(
            row()
                .key("chrome-tab-strip")
                .w(0.0)
                .grow(1.0)
                .scroll_x()
                .hide_bar_x()
                .child(tabs.shrink(0.0)),
        )
    } else {
        titlebar.child(tabs).child(
            text("Drag here or double-click")
                .max_lines(1)
                .tooltip_when_cut()
                .min_w(0.0)
                .font_size(t.text.sm.size)
                .color(c.text_muted),
        )
    };
    row().w(size.0).h(size.1).child(sidebar).child(
        col().grow(1.0).w(0.0).fill(c.page).child(titlebar).child(
            col().pad(t.spacing.s4).gap(t.spacing.s2).child(
                text(format!(
                    "The room the buttons take: {} wide, {} high",
                    inset.leading, inset.height
                ))
                .key("chrome-inset")
                .font_size(t.text.sm.size)
                .color(c.text_body),
            ),
        ),
    )
}

fn dot<S: 'static>(color: Color) -> El<S> {
    el().size(12.0, 12.0).radius(6.0).fill(color)
}

fn view(s: &Chrome, cx: &Cx) -> El<Chrome> {
    // The system says how much room its buttons take.
    let (w, h) = cx.size();
    frame(cx, s, |s| s, cx.titlebar_inset(), false, (w, h))
}

/// The window, not open yet: centred, kept from getting small, remembered between runs, with the
/// sidebar's material under it.
pub fn window() -> Window<Chrome> {
    Window::new("Chrome", (560.0, 320.0), Chrome::default(), view)
        .full_size_content()
        .centered()
        .min_size(420.0, 260.0)
        .remember("chrome")
}
