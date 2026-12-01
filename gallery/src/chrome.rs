//! The chrome window of the gallery: a window whose content runs under the title bar, with a
//! sidebar of the system's material and a title bar the app draws. It opens from the Files page;
//! the page also shows the same frame in a box, with the three window buttons drawn where the
//! system puts its own, since a picture of a window has none.

use weft::{Align, Color, Cx, El, Inset, Material, Theme, Window, col, el, row, text};

/// What the chrome window keeps.
pub struct Chrome {
    pub clicks: u32,
}

/// A window of the system's colours: the traffic lights are drawn for the preview only.
pub fn frame<S: 'static>(t: &Theme, inset: Inset, lights: bool, size: (f32, f32)) -> El<S> {
    let c = &t.colors;
    let side_w = 150.0;
    // The sidebar is a material under the title bar's height too, so the buttons float over it.
    let mut sidebar = col()
        .key("chrome-sidebar")
        .w(side_w)
        .shrink(0.0)
        .pad_xy(t.spacing.s3, 0.0)
        .gap(t.spacing.s2)
        .material(Material::Sidebar);
    // The room of the title bar: the buttons of the system float in it.
    let mut room = row()
        .key("chrome-lights")
        .h(inset.height.max(10.0))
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
    let titlebar = row()
        .key("chrome-titlebar")
        .titlebar()
        .h(inset.height.max(28.0))
        .align(Align::Center)
        .pad_xy(t.spacing.s4, 0.0)
        .child(
            text("Drag here, double-click to zoom")
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted),
        );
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

fn view(_: &Chrome, cx: &Cx) -> El<Chrome> {
    // The system says how much room its buttons take.
    let (w, h) = cx.size();
    frame(cx.theme(), cx.titlebar_inset(), false, (w, h))
}

/// The window, not open yet: centred, kept from getting small, remembered between runs, with the
/// sidebar's material under it.
pub fn window() -> Window<Chrome> {
    Window::new("Chrome", (560.0, 320.0), Chrome { clicks: 0 }, view)
        .full_size_content()
        .centered()
        .min_size(420.0, 260.0)
        .remember("chrome")
}
