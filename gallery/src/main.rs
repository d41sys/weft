//! The gallery: a page for each thing the core can do today, built from theme tokens.
//!
//! ```text
//! cargo run -p weft-gallery                                        # a window
//! cargo run -p weft-gallery -- --snap out.png --size 1100x760 [--dark]
//! cargo run -p weft-gallery -- --script gallery/scripts/layout.weft
//! ```
//!
//! Each entry of the sidebar takes the focus like a list item: Tab walks them, the arrow keys,
//! Home and End move the focus (and the page with it), and a ring shows where it is.

#![forbid(unsafe_code)]

mod chrome;
mod kit;
mod notes;
mod pages;

use weft::motion::Motion;
use weft::{
    Act, Align, Args, Color, Command, Cursor, Cx, El, KeyEvent, Menu, MenuBar, Role, ScrollState,
    Shortcuts, Strings, Theme, col, row, text,
};
use weft_md::Markdown;

use kit::View;

/// One page of the gallery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Layout,
    Text,
    Surfaces,
    Buttons,
    Motion,
    Scrolling,
    LongList,
    Tokens,
    Icons,
    RichText,
    Markdown,
    Streaming,
    Selection,
    TextFields,
    Spelling,
    Overlays,
    Files,
    Shortcuts,
    Media,
    Rtl,
    Accessibility,
    Settings,
}

impl Page {
    pub(crate) const ALL: [Page; 22] = [
        Page::Layout,
        Page::Text,
        Page::Surfaces,
        Page::Buttons,
        Page::Motion,
        Page::Scrolling,
        Page::LongList,
        Page::Tokens,
        Page::Icons,
        Page::RichText,
        Page::Markdown,
        Page::Streaming,
        Page::Selection,
        Page::TextFields,
        Page::Spelling,
        Page::Overlays,
        Page::Files,
        Page::Shortcuts,
        Page::Media,
        Page::Rtl,
        Page::Accessibility,
        Page::Settings,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Page::Layout => "Layout",
            Page::Text => "Text",
            Page::Surfaces => "Surfaces",
            Page::Buttons => "Buttons and states",
            Page::Motion => "Motion",
            Page::Scrolling => "Scrolling",
            Page::LongList => "Long list",
            Page::Tokens => "Tokens",
            Page::Icons => "Icons",
            Page::RichText => "Rich text",
            Page::Markdown => "Markdown",
            Page::Streaming => "Streaming",
            Page::Selection => "Selection",
            Page::TextFields => "Text fields",
            Page::Spelling => "Spelling",
            Page::Overlays => "Overlays",
            Page::Files => "Files",
            Page::Shortcuts => "Shortcuts",
            Page::Media => "Video and sound",
            Page::Rtl => "Right to left",
            Page::Accessibility => "Accessibility",
            Page::Settings => "System settings",
        }
    }

    /// What scripts call the page: `nav-<id>` is its entry in the sidebar and `page-<id>` its
    /// content.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Page::Layout => "layout",
            Page::Text => "text",
            Page::Surfaces => "surfaces",
            Page::Buttons => "buttons",
            Page::Motion => "motion",
            Page::Scrolling => "scrolling",
            Page::LongList => "long",
            Page::Tokens => "tokens",
            Page::Icons => "icons",
            Page::RichText => "rich",
            Page::Markdown => "markdown",
            Page::Streaming => "streaming",
            Page::Selection => "selection",
            Page::TextFields => "fields",
            Page::Spelling => "spelling",
            Page::Overlays => "overlays",
            Page::Files => "files",
            Page::Shortcuts => "shortcuts",
            Page::Media => "media",
            Page::Rtl => "rtl",
            Page::Accessibility => "accessibility",
            Page::Settings => "settings",
        }
    }

    pub(crate) fn blurb(self) -> &'static str {
        match self {
            Page::Layout => {
                "Rows, columns, grow, gap, alignment, absolute placement and a most for a width."
            }
            Page::Text => {
                "Sizes, weights, wrapping, letter spacing, the serif family and colours from the type tokens."
            }
            Page::Surfaces => {
                "Fills, borders, radii (each corner its own), one shadow or several, opacity and clipping."
            }
            Page::Buttons => "Hover, pressed, focus and disabled; a switch; a counter.",
            Page::Motion => {
                "Easing against springs, a dot that breathes, a list item that comes and goes, reduced motion."
            }
            Page::Scrolling => {
                "Nested scrollers, a log that sticks to its end, a strip that goes sideways and says where it is."
            }
            Page::LongList => {
                "Ten thousand rows of which only those in view exist, jumped to at the start, the middle or the end of the view."
            }
            Page::Tokens => "The colours, type, spacing, radii and shadows of the theme.",
            Page::Icons => {
                "Vector icons drawn at the exact device size and tinted with the text colour."
            }
            Page::RichText => {
                "Runs of weight, slant, colour and code, links, clamping, alignment, mixed scripts."
            }
            Page::Markdown => {
                "Headings, lists, quotes, tables, coloured code, images and links, from text, in a few styles."
            }
            Page::Streaming => {
                "A reply that arrives in pieces: only its last block is parsed and shaped again."
            }
            Page::Selection => {
                "Drag over a conversation, browse with the caret, copy as text or as Markdown."
            }
            Page::TextFields => {
                "Fields of one line and of many, a placeholder, read-only and disabled, a message box."
            }
            Page::Spelling => {
                "Wavy dotted lines under misspelled words, checked off the main thread once typing pauses."
            }
            Page::Overlays => {
                "A popover that flips to fit the window, a menu, a select and tooltips, above everything."
            }
            Page::Shortcuts => {
                "Chords for the whole window, and chords of a part that run only while the focus is in it."
            }
            Page::Files => {
                "Dropped files, panels, links, shortcuts, windows, notifications, secrets, quitting and chrome."
            }
            Page::Media => {
                "A video drawn as textures, a short sound, and the microphone with a level meter and its permission."
            }
            Page::Rtl => {
                "Arabic and Hebrew: a mirrored layout, paragraphs from their first letter, carets that follow what is seen, the language of a window (its words from catalogs, its digits, dates and lists) can swap."
            }
            Page::Accessibility => {
                "What a screen reader gets from controls, text, live messages and a long list."
            }
            Page::Settings => {
                "What the person set in the system: the accent, more contrast, less transparency, larger text, wide colour."
            }
        }
    }

    fn index(self) -> usize {
        Page::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    /// The page a navigation key goes to from this one: the next or previous (stopping at the
    /// ends), the first or the last. `None` for any other key.
    fn step(self, key: &str) -> Option<Page> {
        let last = Page::ALL.len() - 1;
        let at = self.index();
        let to = match key {
            "ArrowDown" => (at + 1).min(last),
            "ArrowUp" => at.saturating_sub(1),
            "Home" => 0,
            "End" => last,
            _ => return None,
        };
        Some(Page::ALL[to])
    }
}

/// What the pages change.
pub(crate) struct Gallery {
    pub page: Page,
    /// Buttons: the counter, and the switch.
    pub count: i32,
    pub notify: bool,
    /// Buttons: what the click area last said, whether the disclosure is open, and the order of
    /// the items that can be moved.
    pub taps: String,
    pub details: bool,
    /// Buttons: whether the disclosure with a summary of its own is open.
    pub more: bool,
    pub order: Vec<String>,
    /// Text fields: the caret and selection last read back from the field, and the text of the
    /// field that is read.
    pub caret: Option<weft::FieldSelection>,
    pub probe: String,
    pub marked: String,
    pub note_marks: Vec<weft::Mark>,
    pub note_log: String,
    pub area: String,
    /// Files: the pictures that are previewed across supported formats.
    pub swatch: weft::Picture,
    pub jpeg_sample: weft::Picture,
    pub gif_sample: weft::Picture,
    pub webp_sample: weft::Picture,
    /// Decoded by the system (macOS only), so elsewhere its tile says it failed.
    pub heic_sample: weft::Picture,
    /// Motion: where the balls are, the rows of the list, and the app's own wish for less
    /// movement (the system's reaches the view through `Cx`).
    pub far: bool,
    pub rows: Vec<u32>,
    pub next_row: u32,
    pub reduce: bool,
    /// Motion: the dot breathes while the page waits for something.
    pub busy: bool,
    /// Icons: the round button shows the moon rather than the sun.
    pub moon: bool,
    /// Motion: the ring and the tick are drawn.
    pub drawn: bool,
    /// Rich text: the address of the link last pressed.
    pub link: Option<String>,
    /// Scrolling: the lines of the log, and what the sideways strip last said it shows.
    pub lines: u32,
    pub strip: Option<ScrollState>,
    /// Long list: how many rows, and the id of row 0 (it goes down as rows are added above).
    pub list_count: usize,
    pub list_origin: i64,
    /// Markdown: the long document, and the link last followed (`link`).
    pub markdown: Markdown<Gallery>,
    /// Markdown: the same short text in two styles.
    pub styled: [Markdown<Gallery>; 2],
    /// Markdown: the same short text with the theme's prose tokens and with others.
    pub prose: [Markdown<Gallery>; 2],
    /// Markdown: more languages, maths, diagrams and a long reply; and the link the pointer is
    /// over.
    pub tail: [Markdown<Gallery>; 5],
    pub hovered: Option<String>,
    /// Streaming: the reply so far, and how many of its pieces have come.
    pub stream: Markdown<Gallery>,
    pub sent: usize,
    /// Selection: the bot's reply in a short conversation, and whether caret browsing is on.
    pub chat: Markdown<Gallery>,
    pub caret_browsing: bool,
    /// Text fields: what each holds, and the messages sent.
    pub name: String,
    pub greeting: Option<String>,
    pub short: String,
    pub password: String,
    pub show_password: bool,
    pub bio: String,
    pub draft: String,
    pub messages: Vec<String>,
    /// Spelling: what the checked fields hold.
    pub note: String,
    pub spell_line: String,
    pub spell_vi: String,
    /// Overlays: the button the popover is open against, whether the menu and the select are
    /// open, the option chosen, the grid item of the menu, and the action last taken.
    pub popover: Option<&'static str>,
    pub menu_open: bool,
    pub fruit_open: bool,
    pub fruit: Option<usize>,
    /// The row of the list whose menu is open.
    pub row_menu: Option<usize>,
    pub grid: bool,
    pub last: String,
    /// Shortcuts: what the list's own chords did last.
    pub scoped_last: String,
    /// Where the context menu of the message is open, and what it last did.
    pub context: Option<weft::Point>,
    pub context_last: String,
    /// What the field with the menu of its own holds.
    pub context_field: String,
    /// Files: files are over the drop zone, the names of those dropped, and what a panel
    /// answered last.
    pub dropping: bool,
    /// Files: the second window, and what the system-wide hot key said (`None` when none was
    /// registered) with how many times it was pressed.
    pub notes: weft::Window<notes::Notes>,
    pub hotkey: Option<String>,
    pub hotkey_presses: u32,
    pub dropped: Vec<String>,
    pub chosen: String,
    /// What the typed drop zone was last given, and what the picture view says it is at.
    pub typed: String,
    pub zoomed: String,
    /// Right to left: the field with Arabic in it, whether the window was turned around, and
    /// the count the plural phrase is read for.
    pub arabic_field: String,
    /// Rich text: the field with Vietnamese letters whose marks are apart.
    pub marks_field: String,
    /// The language the Right to left page chose for the window: `en`, `vi` or `ar`.
    pub language: &'static str,
    pub files: i32,
    /// Files: what the last notification response said, and what the person allowed.
    pub inbox: String,
    pub permission: String,
    /// Files: the secret being typed, and what the store last answered.
    pub secret_field: String,
    pub secret_note: String,
    /// Files: unsaved work, what refused a close or a quit last, what the app was opened with,
    /// the last sleep or wake, whether it starts at login, and what the Dock menu did.
    pub unsaved: bool,
    pub lifecycle_note: String,
    pub opened: Vec<String>,
    pub power_note: String,
    pub login: bool,
    pub dock_note: String,
    /// Accessibility: the controls, the field and the announcements on the demo page.
    a11y: pages::Accessibility,
    /// Files: the chrome window.
    pub chrome: weft::Window<chrome::Chrome>,
    /// Media: the clip and the tone, which are bundled with the gallery, and what the last
    /// recording said.
    pub clip: weft::Video,
    pub tone: weft::Sound,
    pub mic_note: String,
}

/// What a link in a document does: the page says which it was.
fn follow(s: &mut Gallery, _: &mut Act, url: &str) {
    s.link = Some(url.to_string());
}

impl Gallery {
    fn new() -> Gallery {
        Gallery {
            page: Page::Layout,
            count: 0,
            notify: true,
            taps: "Nothing clicked yet.".into(),
            details: false,
            more: false,
            order: ["Draft", "Review", "Ship", "Retire"]
                .map(String::from)
                .to_vec(),
            caret: None,
            probe: "Move the caret here".into(),
            marked: "Ask {user:7} about the docs, and see the report.".into(),
            note_marks: vec![
                weft::Mark::new(4..12, "mention", "7")
                    .concealing("@Ada Lovelace")
                    .named("Ada Lovelace"),
                weft::Mark::link(23..27, "https://example.org/docs"),
            ],
            note_log: "Nothing pressed yet.".into(),
            area: String::new(),
            swatch: weft::Picture::from_bytes(include_bytes!("../assets/swatch.png").to_vec()),
            jpeg_sample: weft::Picture::from_bytes(include_bytes!("../assets/swatch.jpg").to_vec()),
            gif_sample: weft::Picture::from_bytes(include_bytes!("../assets/swatch.gif").to_vec()),
            webp_sample: weft::Picture::from_bytes(
                include_bytes!("../assets/swatch.webp").to_vec(),
            ),
            heic_sample: weft::Picture::from_bytes(
                include_bytes!("../assets/swatch.heic").to_vec(),
            ),
            far: false,
            rows: vec![1, 2, 3],
            next_row: 4,
            reduce: false,
            busy: false,
            moon: false,
            drawn: false,
            link: None,
            lines: 18,
            strip: None,
            list_count: 10_000,
            list_origin: 0,
            markdown: {
                let mut doc = Markdown::new().key("doc").on_link(follow);
                doc.set(pages::SAMPLE);
                doc
            },
            styled: [
                {
                    let mut md = Markdown::new().key("plain").on_link(follow);
                    md.set(pages::STYLED);
                    md
                },
                {
                    let mut md = Markdown::new()
                        .key("soft")
                        .on_link(follow)
                        .style(pages::SOFT);
                    md.set(pages::STYLED);
                    md
                },
            ],
            prose: [
                {
                    let mut md = Markdown::new().key("prose-default").on_link(follow);
                    md.set(pages::PROSE);
                    md
                },
                {
                    let mut md = Markdown::new()
                        .key("prose-set")
                        .on_link(follow)
                        .prose(pages::spaced_prose());
                    md.set(pages::PROSE);
                    md
                },
            ],
            tail: [
                {
                    let mut md = Markdown::new().key("langs").on_link(follow);
                    md.set(pages::LANGUAGES[0]);
                    md
                },
                {
                    let mut md = Markdown::new().key("maths").on_link(follow);
                    md.set(pages::MATHS);
                    md
                },
                {
                    let mut md = Markdown::new().key("diagrams").on_link(follow);
                    md.set(pages::DIAGRAMS);
                    md
                },
                {
                    let mut md = Markdown::new()
                        .key("long")
                        .on_link(follow)
                        .readable_width(520.0)
                        .soft_breaks(true)
                        .on_link_hover(|s: &mut Gallery, _, over| {
                            s.hovered = over.map(|l| l.url.to_string());
                        })
                        .on_task(|s: &mut Gallery, _, task| s.tail[3].toggle_task(&task));
                    md.set(pages::LONG);
                    md
                },
                {
                    let mut md = Markdown::new().key("langs2").on_link(follow);
                    md.set(pages::LANGUAGES[1]);
                    md
                },
            ],
            hovered: None,
            stream: Markdown::new().key("reply").reveal(true).on_link(follow),
            sent: 0,
            chat: {
                let mut reply = Markdown::new().key("chat").on_link(follow);
                reply.set(pages::CHAT_REPLY);
                reply
            },
            caret_browsing: false,
            name: String::new(),
            greeting: None,
            short: String::new(),
            password: String::new(),
            show_password: false,
            bio: "Writes small tools.\nLikes plain text.".to_string(),
            draft: String::new(),
            messages: Vec::new(),
            note: "Teh quick brown fox jumpd over the lazy dog.".to_string(),
            spell_line: "Plese check this".to_string(),
            spell_vi: "Xin chào, tiêng Việt".to_string(),
            popover: None,
            menu_open: false,
            fruit_open: false,
            fruit: None,
            row_menu: None,
            grid: false,
            last: String::new(),
            scoped_last: String::new(),
            context: None,
            context_last: String::new(),
            context_field: "Select some of this text".into(),
            dropping: false,
            notes: notes::window(),
            hotkey: None,
            hotkey_presses: 0,
            dropped: Vec::new(),
            chosen: String::new(),
            typed: String::new(),
            zoomed: "Zoom 100%".into(),
            arabic_field: "مرحبا بالعالم, hello world 123".into(),
            marks_field: "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t".into(),
            language: "en",
            files: 1,
            inbox: "No notification answered yet".into(),
            permission: "not asked".into(),
            secret_field: String::new(),
            secret_note: "Nothing kept yet".into(),
            unsaved: false,
            lifecycle_note: "Nothing refused yet".into(),
            opened: Vec::new(),
            power_note: "No sleep or wake yet".into(),
            login: false,
            dock_note: "Dock menu: New Note".into(),
            a11y: pages::Accessibility::default(),
            chrome: chrome::window(),
            clip: weft::Video::from_bytes(include_bytes!("../assets/sample.mp4").to_vec(), "mp4")
                .captions("Tiếng Việt", "vi", pages::VIETNAMESE_CAPTIONS),
            tone: weft::Sound::from_bytes(include_bytes!("../assets/tone.wav").to_vec(), "wav"),
            mic_note: "Nothing recorded yet".into(),
        }
    }

    /// Sends the message being written, if it says anything, and keeps the focus in the box.
    fn send(&mut self, act: &mut Act) {
        let text = self.draft.trim().to_string();
        if !text.is_empty() {
            self.messages.push(text);
            self.draft.clear();
        }
        act.focus("message");
    }
}

const SIDEBAR_W: f32 = 208.0;

fn nav_item(t: &Theme, page: Page, selected: bool) -> View {
    let c = &t.colors;
    let fill = if selected {
        c.selection
    } else {
        Color::TRANSPARENT
    };
    let hover = if selected { c.selection } else { kit::hover(t) };
    row()
        .key(format!("nav-{}", page.id()))
        .role(Role::ListItem)
        .label(page.name())
        .h(32.0)
        .shrink(0.0)
        .pad_xy(t.spacing.s3, 0.0)
        .radius(t.radii.medium)
        .fill(fill)
        .hover_fill(hover)
        .animate(Motion::ease(t.motion.fast))
        .cursor(Cursor::Pointer)
        .align(Align::Center)
        .focusable()
        .focus_ring(t.colors.focus_ring)
        .on_press_with(move |s: &mut Gallery, a: &mut Act| {
            s.page = page;
            // The list scrolls when the window is low: the page that was chosen stays in sight.
            a.scroll_into_view(format!("nav-{}", page.id()));
        })
        .on_key_with(move |s: &mut Gallery, a: &mut Act, ev: &KeyEvent| {
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            let Some(to) = page.step(&ev.key) else {
                return false;
            };
            // The page follows the focus.
            s.page = to;
            a.focus(format!("nav-{}", to.id()));
            true
        })
        .child(
            text(page.name())
                .font_size(t.text.sm.size + 1.0)
                .weight(if selected {
                    t.text.weight.semibold
                } else {
                    t.text.weight.regular
                })
                .color(if selected { c.text_strong } else { c.text_body }),
        )
}

/// The list of pages: each entry takes the focus, and a ring shows it.
fn sidebar(s: &Gallery, t: &Theme) -> View {
    let c = &t.colors;
    col()
        .key("sidebar")
        .role(Role::List)
        .label("Pages")
        .w(SIDEBAR_W)
        .shrink(0.0)
        .pad(t.spacing.s2)
        .gap(2.0)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .shadow(t.shadows.low)
        .child(
            col()
                .pad_xy(t.spacing.s3, t.spacing.s3)
                .gap(2.0)
                .child(
                    text("weft")
                        .font_size(t.text.xl.size)
                        .weight(t.text.weight.bold)
                        .color(c.text_strong),
                )
                .child(
                    text("gallery")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
        )
        // The pages scroll when the window is too low for all of them.
        .child(
            col()
                .key("pages")
                .grow(1.0)
                .h(0.0)
                .gap(2.0)
                .scroll_y()
                .children(Page::ALL.iter().map(|&p| nav_item(t, p, p == s.page))),
        )
        .child(
            text("Tab, then the arrow keys")
                .font_size(t.text.xs.size)
                .color(c.text_faint)
                .pad_xy(t.spacing.s3, t.spacing.s2),
        )
}

fn content(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let body = match s.page {
        Page::Layout => pages::layout(t),
        Page::Text => pages::typography(cx),
        Page::Surfaces => pages::surfaces(t),
        Page::Buttons => pages::buttons(s, cx),
        Page::Motion => pages::motion(s, cx),
        Page::Scrolling => pages::scrolling(s, cx),
        Page::LongList => pages::long_list(s, cx),
        Page::Tokens => pages::tokens(cx),
        Page::Icons => pages::icons(s, t),
        Page::RichText => pages::rich_text(s, cx),
        Page::Markdown => pages::markdown(s, cx),
        Page::Streaming => pages::streaming(s, cx),
        Page::Selection => pages::selection(s, cx),
        Page::TextFields => pages::text_fields(s, cx),
        Page::Spelling => pages::spelling(s, t),
        Page::Overlays => pages::overlays(s, cx),
        Page::Files => pages::files(s, cx),
        Page::Shortcuts => pages::shortcuts(s, cx),
        Page::Media => pages::media(s, cx),
        Page::Rtl => pages::rtl(s, cx),
        Page::Accessibility => pages::accessibility(s, cx),
        Page::Settings => pages::settings(cx),
    };
    col()
        .key(format!("page-{}", s.page.id()))
        // A width of 0 that grows: the page takes what the sidebar leaves and its text wraps to
        // fit, whatever width it would like on one line.
        .w(0.0)
        .grow(1.0)
        .pad(t.spacing.s2)
        .gap(t.spacing.s4)
        .child(
            col()
                .child(
                    text(s.page.name())
                        .role(Role::Heading)
                        .font_size(t.text.xl.size)
                        .weight(t.text.weight.bold)
                        .color(c.text_strong),
                )
                .child(
                    text(s.page.blurb())
                        .font_size(t.text.md.size)
                        .color(c.text_muted),
                ),
        )
        .child(body)
}

fn view(s: &Gallery, cx: &Cx) -> El<Gallery> {
    let t = cx.theme();
    row()
        .fill(t.colors.page)
        .pad(12.0)
        .gap(12.0)
        .child(sidebar(s, t))
        .child(content(s, cx))
}

/// Counts what the heap holds, so a trace of the gallery can say what the process keeps.
#[global_allocator]
static ALLOC: weft::CountingAlloc = weft::CountingAlloc;

fn main() -> Result<(), String> {
    let args = Args::from_env()?;
    // A chord of the system, one running copy and the links of the app are for a window, not
    // for a script or a picture.
    let windowed = !args.headless();
    args.launch_with(
        "weft gallery",
        (1100.0, 760.0),
        Gallery::new(),
        view,
        move |rt| {
            setup(rt);
            if windowed {
                hotkey(rt);
                one_copy(rt);
            }
        },
    )
}

/// The link scheme of the gallery: `weft-gallery://anything` opens it.
const SCHEME: &str = "weft-gallery";

/// A second launch hands its links and files to the running copy, whose System page lists them.
fn one_copy(rt: &mut weft::Runtime<Gallery>) {
    rt.single_instance();
    // A copy that is not in its bundle on macOS has no Info.plist to claim the scheme with; its
    // links still reach it from the arguments of a launch.
    if let Err(e) = rt.claim_scheme(SCHEME) {
        eprintln!("weft gallery: the system was not told of {SCHEME} links: {e}");
    }
}

/// The menu bar: the app's own items sit among the ones the system has, and the check mark on
/// Grid follows the state.
fn menu_bar(s: &Gallery) -> MenuBar<Gallery> {
    MenuBar::new("weft gallery")
        .menu(Menu::app(
            "weft gallery",
            [Command::new("Settings…").shortcut("settings").into()],
        ))
        .menu(Menu::file(
            &Strings::new(),
            [
                Command::new("New").shortcut("new").into(),
                Command::new("Open…").shortcut("open").into(),
                Command::new("Notes Window").shortcut("notes").into(),
            ],
        ))
        .menu(Menu::edit(&Strings::new()))
        .menu(Menu::view(
            &Strings::new(),
            [Command::new("Grid").shortcut("grid").checked(s.grid).into()],
        ))
        .menu(Menu::window(&Strings::new(), []))
}

/// The app's shortcuts, which a menu shows, and where the answer of a file panel goes.
fn setup(rt: &mut weft::Runtime<Gallery>) {
    let say = |what: &'static str| move |s: &mut Gallery, _: &mut Act| s.last = what.to_string();
    rt.set_shortcuts(
        Shortcuts::new()
            .bind("mod+n", "new", say("New"))
            .bind("mod+o", "open", say("Open"))
            .bind("mod+,", "settings", say("Settings"))
            .bind("mod+shift+n", "notes", |s: &mut Gallery, a: &mut Act| {
                a.open_window(&s.notes);
            })
            .bind("mod+g", "grid", |s: &mut Gallery, _: &mut Act| {
                s.grid = !s.grid;
                s.last = "Grid".to_string();
            }),
    );
    rt.set_menu_bar(menu_bar);
    rt.set_dock_menu(dock_menu);
    system(rt);
    rt.set_catalogs(pages::catalogs());
    rt.on_recording(|s: &mut Gallery, _, ev| {
        s.mic_note = match ev {
            weft::RecordingEvent::Permission(p) => format!("Microphone: {p:?}"),
            weft::RecordingEvent::Started => "Recording".to_string(),
            weft::RecordingEvent::Finished(r) => format!(
                "Recorded {} ({}, {} KB)",
                weft::format_time(r.duration),
                r.extension,
                r.data.len().div_ceil(1024)
            ),
            weft::RecordingEvent::Failed(e) => format!("Not recorded: {e}"),
        };
    });
    rt.on_file_choice(|s: &mut Gallery, _, choice| {
        s.chosen = match choice.paths.first() {
            Some(path) => format!(
                "{}: {}",
                choice.tag,
                path.file_name().unwrap_or_default().to_string_lossy()
            ),
            None => format!("{}: cancelled", choice.tag),
        };
    });
}

/// The items of the Dock menu, above the list of the app's windows.
fn dock_menu(_: &Gallery) -> Menu<Gallery> {
    Menu::new("Dock")
        .command(
            Command::new("New Note").action(|s: &mut Gallery, a: &mut Act| {
                s.dock_note = "Dock menu: New Note chosen".into();
                a.open_window(&s.notes);
            }),
        )
        .separator()
        .windows()
}

/// What the system tells the app about itself: notifications, secrets, links and files, a close
/// or a quit, sleep and wake, and the window's own state.
fn system(rt: &mut weft::Runtime<Gallery>) {
    use weft::{CredentialKind, NotificationResponse, OpenTarget, Power, QuitReason};
    rt.set_app_id("dev.weft.gallery");
    rt.on_notification_event(|s: &mut Gallery, _, e| {
        s.inbox = match &e.response {
            NotificationResponse::Click => format!("Clicked: {} ({})", e.id, e.payload),
            NotificationResponse::Button(b) => format!("Button {b}: {} ({})", e.id, e.payload),
            NotificationResponse::Reply(text) => {
                format!("Answered {} with {} characters", e.id, text.chars().count())
            }
            NotificationResponse::Dismiss => format!("Dismissed: {}", e.id),
        };
    });
    rt.on_notification_permission(|s: &mut Gallery, _, p| {
        s.permission = format!("{p:?}").to_lowercase();
    });
    rt.on_credential(|s: &mut Gallery, _, answer| {
        // The note says what happened, never the secret itself.
        s.secret_note = match (&answer.result, answer.kind) {
            (Ok(Some(secret)), _) => {
                format!("Read back {} characters", secret.expose().chars().count())
            }
            (Ok(None), CredentialKind::Delete) => "Forgotten".into(),
            (Ok(None), _) => "Kept".into(),
            (Err(e), _) => e.to_string(),
        };
    });
    rt.on_open(|s: &mut Gallery, _, target| {
        s.opened.push(match target {
            OpenTarget::Url(url) => url.clone(),
            OpenTarget::File(path) => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        });
    });
    rt.on_close_request(|s: &mut Gallery, _| {
        if s.unsaved {
            s.lifecycle_note = "The window was kept open: there is unsaved work".into();
        }
        !s.unsaved
    });
    rt.on_quit(|s: &mut Gallery, _, why| {
        // A person who quits is asked; a logout or a shutdown is not to be held up.
        let keep = s.unsaved && why == QuitReason::User;
        s.lifecycle_note = if keep {
            "Quit refused: there is unsaved work".into()
        } else {
            format!("Quitting: {why:?}")
        };
        !keep
    });
    rt.on_power(|s: &mut Gallery, _, p| {
        s.power_note = match p {
            Power::Sleep => "The machine went to sleep".into(),
            Power::Wake => "The machine woke".into(),
        };
    });
}

/// The chord that opens the notes window from any program.
const HOTKEY: &str = "ctrl+alt+cmd+g";

/// Registers it, and says in the state how that went.
fn hotkey(rt: &mut weft::Runtime<Gallery>) {
    let said = match rt.register_hotkey(HOTKEY, |s: &mut Gallery, a: &mut Act| {
        s.hotkey_presses += 1;
        a.open_window(&s.notes);
    }) {
        Ok(_) => Some("Ctrl+Alt+Cmd+G".to_string()),
        Err(_) => None,
    };
    rt.update(move |s, _| s.hotkey = said);
}
