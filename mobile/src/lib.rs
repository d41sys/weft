//! An app for a phone, small enough to read: a list that scrolls with a finger and keeps going
//! after it lifts, a long press that opens a menu, a photograph to pinch, a text field with the
//! soft keyboard, the back button, and the share sheet. It keeps clear of the status bar, the
//! notch and the gesture bar (`Cx::safe_area`) and rises over the keyboard (`Cx::keyboard`).
//!
//! ```text
//! cargo run -p weft-mobile                        # a window on a desktop
//! cargo run -p weft-mobile -- --snap out.png --size 390x844
//! cargo run -p weft-mobile -- --script mobile/scripts/tour.weft
//! ```
//!
//! On a phone it is built as a library (Android) or a program (iOS); see `PORTING.md`.

use weft::motion::Motion;
use weft::{
    Align, Args, Color, ColorExt, Cursor, Cx, El, Justify, MenuItem, Picture, Role, col,
    context_menu, el, list, picture_view, row, text, text_field,
};

/// What the person is looking at.
#[derive(Clone, Copy, PartialEq)]
enum Screen {
    List,
    Row(usize),
}

/// State of the phone sample app across its list and row detail screens.
pub struct App {
    screen: Screen,
    /// The note typed on a row's page.
    note: String,
    /// Where the menu of a row that was held down is, and which row it is for.
    menu: Option<(usize, weft::Point)>,
    /// What the last thing done was, said on the list.
    said: String,
    photo: Picture,
    pinned: Vec<usize>,
}

impl App {
    /// Creates the initial app state on the places list screen.
    pub fn new() -> App {
        App {
            screen: Screen::List,
            note: String::new(),
            menu: None,
            said: "Hold a row for its menu".to_string(),
            photo: Picture::from_bytes(include_bytes!("../assets/photo.png").to_vec()),
            pinned: Vec::new(),
        }
    }
}

impl Default for App {
    fn default() -> App {
        App::new()
    }
}

const ROWS: usize = 80;
const LINK: &str = "https://example.com";

fn title(i: usize) -> String {
    const PLACES: [&str; 8] = [
        "Harbour",
        "Orchard",
        "Quarry",
        "Meadow",
        "Lighthouse",
        "Market",
        "Ridge",
        "Station",
    ];
    format!("{} {}", PLACES[i % PLACES.len()], i / PLACES.len() + 1)
}

/// The window is the whole screen, so the content is padded by what the system keeps for itself.
fn page(cx: &Cx, body: El<App>) -> El<App> {
    let t = cx.theme();
    let safe = cx.safe_area();
    // The keyboard covers the gesture bar it sits on: the larger of the two is the bottom.
    let bottom = safe.bottom.max(cx.keyboard());
    col()
        .key("page")
        .fill(t.colors.page)
        .pad_edges(weft::Edges {
            top: safe.top + t.spacing.s3,
            right: safe.right + t.spacing.s4,
            bottom: bottom + t.spacing.s3,
            left: safe.left + t.spacing.s4,
        })
        .gap(t.spacing.s3)
        .child(body)
}

fn button(cx: &Cx, key: &str, label: &str) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    el().key(key)
        .role(Role::Button)
        .label(label)
        .h(48.0)
        .w_full()
        .radius(t.radii.medium)
        .fill(c.accent)
        .pressed_fill(c.accent_hover)
        .animate(Motion::ease(t.motion.fast))
        .cursor(Cursor::Pointer)
        .focusable()
        .focus_ring(c.focus_ring)
        .center()
        .child(text(label).color(Color::WHITE).weight(t.text.weight.bold))
}

fn list_row(cx: &Cx, s: &App, i: usize) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let pinned = s.pinned.contains(&i);
    row()
        .key(format!("row-{i}"))
        .role(Role::Button)
        .label(title(i))
        .h(56.0)
        .w_full()
        .pad_xy(t.spacing.s3, 0.0)
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .radius(t.radii.medium)
        .fill(c.raised)
        .pressed_fill(c.raised.mix(c.text_faint, 0.15))
        .on_press(move |s: &mut App| s.screen = Screen::Row(i))
        // A finger held on the row opens its menu where it is (`ContextEvent::at`).
        .on_context_menu(move |s: &mut App, ev| s.menu = Some((i, ev.at)))
        .child(text(title(i)).color(c.text_strong))
        .child(text(if pinned { "pinned" } else { "" }).color(c.accent))
}

fn list_screen(cx: &Cx, s: &App) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let safe = cx.safe_area();
    let body = col()
        .gap(t.spacing.s3)
        .h_full()
        .child(
            text("Places")
                .role(Role::Heading)
                .font_size(28.0)
                .weight(t.text.weight.bold)
                .color(c.text_strong),
        )
        .child(text(s.said.clone()).key("said").color(c.text_muted))
        .child(
            text(format!(
                "safe area {:.0} {:.0} {:.0} {:.0}, keyboard {:.0}",
                safe.top,
                safe.left,
                safe.bottom,
                safe.right,
                cx.keyboard()
            ))
            .key("safe")
            .font_size(t.text.sm.size)
            .color(c.text_faint),
        )
        .child(
            // The list scrolls under a finger and keeps going after it lifts.
            col().key("scroller").h_full().scroll_y().child(
                list(
                    "rows",
                    ROWS,
                    |i| format!("row-{i}"),
                    |s: &App, cx: &Cx, i| list_row(cx, s, i),
                )
                .gap(t.spacing.s2),
            ),
        );
    let mut e = page(cx, body);
    if let Some((i, at)) = s.menu {
        let pinned = s.pinned.contains(&i);
        e = e.child(context_menu(
            cx,
            "row-menu",
            at,
            vec![
                MenuItem::new("Open").on_press(move |s: &mut App| s.screen = Screen::Row(i)),
                MenuItem::new(if pinned { "Unpin" } else { "Pin" }).on_press(move |s: &mut App| {
                    if pinned {
                        s.pinned.retain(|&p| p != i);
                    } else {
                        s.pinned.push(i);
                    }
                    s.said = format!(
                        "{} {}",
                        title(i),
                        if pinned { "unpinned" } else { "pinned" }
                    );
                }),
                MenuItem::separator(),
                MenuItem::new("Share").on_press_with(move |s: &mut App, a| {
                    a.share(format!("{} - {LINK}", title(i)));
                    s.said = format!("Shared {}", title(i));
                }),
            ],
            |s: &mut App| s.menu = None,
        ));
    }
    e
}

fn row_screen(cx: &Cx, s: &App, i: usize) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let body = col()
        .key("body")
        .gap(t.spacing.s3)
        .h_full()
        .scroll_y()
        .child(
            text(title(i))
                .role(Role::Heading)
                .font_size(28.0)
                .weight(t.text.weight.bold)
                .color(c.text_strong),
        )
        .child(
            text("Pinch the photograph to zoom it, drag it to move it once it is larger than the frame.")
                .color(c.text_muted),
        )
        .child(
            picture_view(&s.photo)
                .key("photo")
                .w_full()
                .h(220.0)
                .radius(t.radii.medium)
                .label(title(i)),
        )
        .child(
            text_field("note")
                .key("note")
                .w_full()
                .pad(t.spacing.s3)
                .border(1.0, c.line)
                .radius(t.radii.medium)
                .placeholder("A note")
                .value(&s.note)
                .on_change(|s: &mut App, _, new| s.note = new.to_string()),
        )
        .child(button(cx, "share", "Share").on_press_with(move |s: &mut App, a| {
            let note = if s.note.is_empty() { title(i) } else { s.note.clone() };
            a.share(format!("{note} - {LINK}"));
        }))
        .child(button(cx, "copy", "Copy the note").on_press_with(|s: &mut App, a| {
            a.copy(s.note.clone());
        }))
        .child(button(cx, "link", "Open the link").on_press_with(|_: &mut App, a| a.open_url(LINK)))
        .child(button(cx, "back", "Back").on_press(|s: &mut App| s.screen = Screen::List));
    page(cx, body)
}

fn view(s: &App, cx: &Cx) -> El<App> {
    match s.screen {
        Screen::List => list_screen(cx, s),
        Screen::Row(i) => row_screen(cx, s, i),
    }
}

/// The back button of a phone: from a row's page to the list. On the list there is nothing to go
/// back to, and the system puts the app in the background.
fn back(s: &mut App, _: &mut weft::Act) -> bool {
    if s.screen == Screen::List {
        return false;
    }
    s.screen = Screen::List;
    true
}

/// Runs the app: the window of a desktop, or the whole screen of a phone.
pub fn run() -> Result<(), String> {
    let args = Args::from_env()?;
    args.launch_with(
        "weft mobile",
        (390.0, 844.0),
        App::new(),
        view,
        |rt: &mut weft::Runtime<App>| rt.on_back(back),
    )
}

weft_platform::mobile_main!(run);
