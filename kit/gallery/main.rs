//! The kit's gallery: a page for each group of parts, built from theme tokens, with its own
//! sidebar.
//!
//! ```text
//! cargo run -p weft-kit --bin kit-gallery                                     # a window
//! cargo run -p weft-kit --bin kit-gallery -- --snap out.png --size 1100x900 [--dark]
//! cargo run -p weft-kit --bin kit-gallery -- --script kit/scripts/controls.weft
//! ```

mod pages;

use weft::motion::Motion;
use weft::{Act, Align, Args, Cursor, Cx, El, Key, KeyEvent, Role, col, row, text};
use weft_kit::{
    Check, ComboModel, ComposerModel, Edge, HoverModel, NumberModel, SidebarModel, SliderModel,
    SplitModel, TabsModel, Toast, Toasts,
};

/// One page of the gallery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Actions,
    Controls,
    Feedback,
    Shell,
    Chat,
    Media,
    Data,
}

impl Page {
    pub(crate) const ALL: [Page; 7] = [
        Page::Actions,
        Page::Controls,
        Page::Feedback,
        Page::Shell,
        Page::Chat,
        Page::Media,
        Page::Data,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Page::Actions => "Buttons and menus",
            Page::Controls => "Form controls",
            Page::Feedback => "Feedback",
            Page::Shell => "Containers and shell",
            Page::Chat => "Chat",
            Page::Media => "Video and sound",
            Page::Data => "Data",
        }
    }

    /// What scripts call the page: `nav-<id>` is its entry in the sidebar and `page-<id>` its
    /// content.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Page::Actions => "actions",
            Page::Controls => "controls",
            Page::Feedback => "feedback",
            Page::Shell => "shell",
            Page::Chat => "chat",
            Page::Media => "media",
            Page::Data => "data",
        }
    }

    pub(crate) fn blurb(self) -> &'static str {
        match self {
            Page::Actions => {
                "Buttons in four looks and three sizes, a menu with icons, badges, checks and a submenu, a popover, a grouped select, tabs that close, pin and overflow, and a page with a toolbar."
            }
            Page::Controls => {
                "Checkbox, radio, switch, segmented control, slider, stepper, a labelled field and a combobox."
            }
            Page::Feedback => {
                "Progress, spinner, badge, avatar, banner, empty state, and toasts that queue and wait."
            }
            Page::Shell => {
                "Card, tabs, toolbar, breadcrumb, shortcut hints, split view, sidebar, dialog, sheet and hover card."
            }
            Page::Media => {
                "The controls of a video, with the keys of a player and a full-window button, and the level meter of a recording."
            }
            Page::Data => {
                "A table of a hundred thousand rows, a tree that loads a branch when it is opened, a tree of files, and a diff with comments."
            }
            Page::Chat => {
                "A long conversation with find (Cmd+F), messages that end with their time, and a composer with suggestions for @ and /."
            }
        }
    }
}

/// What the pages keep.
pub(crate) struct Kit {
    pub page: Page,
    // Actions
    pub acted: String,
    pub loading: bool,
    pub saves: u32,
    pub menu_open: bool,
    pub lines: bool,
    pub wrap: bool,
    pub popover: bool,
    pub region: Option<usize>,
    pub region_open: bool,
    pub files: Vec<(String, String, bool)>,
    pub file: usize,
    pub file_tabs: TabsModel,
    // Controls
    pub all: [bool; 3],
    pub plan: Option<usize>,
    pub view: Option<usize>,
    pub notify: bool,
    pub volume: SliderModel,
    pub quantity: NumberModel,
    pub name: String,
    pub fruit: ComboModel,
    // Feedback
    pub progress: f64,
    pub toasts: Toasts,
    pub banner: bool,
    pub undone: u32,
    // Shell
    pub tab: usize,
    pub tabs: Vec<String>,
    pub dialog: bool,
    pub sheet: Option<Edge>,
    pub split: SplitModel,
    pub rail: SidebarModel,
    pub open_row: Option<String>,
    pub rows: Vec<(String, String)>,
    pub hover: HoverModel,
    pub path: Vec<String>,
    pub bold: bool,
    pub card_presses: u32,
    pub last: String,
    // Chat
    pub chat: Vec<pages::Msg>,
    pub find_open: bool,
    pub find_query: String,
    pub find_status: Option<weft::FindStatus>,
    pub composer: ComposerModel,
    pub sent_files: usize,
    // Media
    pub clip: weft::Video,
    pub media: weft_kit::MediaModel,
    pub media_note: String,
    pub mic_note: String,
    // Data
    pub data: pages::DataState,
}

impl Kit {
    fn new() -> Kit {
        let mut toasts = Toasts::new(3);
        // The gallery starts with none: scripts push the ones they want.
        toasts.clear();
        Kit {
            page: Page::Controls,
            acted: String::new(),
            loading: false,
            saves: 0,
            menu_open: false,
            lines: true,
            wrap: false,
            popover: false,
            region: None,
            region_open: false,
            files: pages::files(),
            file: 2,
            file_tabs: TabsModel::new(),
            all: [true, false, false],
            plan: Some(1),
            view: Some(0),
            notify: true,
            volume: SliderModel::new(40.0),
            quantity: NumberModel::new(2.0),
            name: String::new(),
            fruit: ComboModel::new(""),
            progress: 0.62,
            toasts,
            banner: true,
            undone: 0,
            tab: 0,
            tabs: ["Overview", "Activity", "Settings"]
                .map(String::from)
                .to_vec(),
            dialog: false,
            sheet: None,
            split: SplitModel::new(180.0).range(80.0, 360.0),
            rail: SidebarModel::new(),
            open_row: Some("inbox".into()),
            rows: [
                ("inbox", "Inbox"),
                ("drafts", "Drafts"),
                ("sent", "Sent"),
                ("archive", "Archive"),
            ]
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .to_vec(),
            hover: HoverModel::new(),
            path: ["Home", "Projects", "Weft"].map(String::from).to_vec(),
            bold: false,
            card_presses: 0,
            last: String::new(),
            chat: pages::conversation(),
            find_open: false,
            find_query: String::new(),
            find_status: None,
            composer: ComposerModel::new(),
            sent_files: 0,
            // The clip the core gallery bundles, found beside the sources when they are there.
            clip: weft::Video::from_file(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../gallery/assets/sample.mp4"
            ))
            .looping(true),
            media: weft_kit::MediaModel::new(),
            media_note: "Nothing pressed yet".into(),
            mic_note: "Nothing recorded yet".into(),
            data: pages::DataState::new(),
        }
    }

    /// The notice the buttons of the feedback page push.
    pub(crate) fn notify_saved(&mut self) {
        self.toasts.push(
            Toast::new(weft_kit::Tone::Success, "Changes saved.")
                .title("Saved")
                .action("Undo"),
        );
    }

    pub(crate) fn all_state(&self) -> Check {
        match self.all.iter().filter(|&&b| b).count() {
            0 => Check::Off,
            3 => Check::On,
            _ => Check::Mixed,
        }
    }
}

const SIDEBAR_W: f32 = 200.0;

fn nav_item(cx: &Cx, page: Page, selected: bool) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    row()
        .key(format!("nav-{}", page.id()))
        .role(Role::ListItem)
        .label(page.name())
        .selected(selected)
        .h(32.0)
        .pad_xy(t.spacing.s3, 0.0)
        .radius(t.radii.medium)
        .fill(if selected {
            c.selection
        } else {
            weft::Color::TRANSPARENT
        })
        .hover_fill(if selected {
            c.selection
        } else {
            pages::hover(t)
        })
        .animate(Motion::ease(t.motion.fast))
        .cursor(Cursor::Pointer)
        .align(Align::Center)
        .focusable()
        .focus_ring(c.focus_ring)
        .on_press(move |s: &mut Kit| s.page = page)
        .on_key_with(move |s: &mut Kit, a: &mut Act, ev: &KeyEvent| {
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            let all = Page::ALL;
            let at = all.iter().position(|p| *p == page).unwrap_or(0);
            let to = match ev.key.as_str() {
                "ArrowDown" => all[(at + 1) % all.len()],
                "ArrowUp" => all[(at + all.len() - 1) % all.len()],
                _ => return false,
            };
            s.page = to;
            a.focus(Key::from(format!("nav-{}", to.id())));
            true
        })
        .child(
            text(page.name())
                .font_size(t.text.md.size)
                .weight(if selected {
                    t.text.weight.semibold
                } else {
                    t.text.weight.regular
                })
                .color(if selected { c.text_strong } else { c.text_body }),
        )
}

fn sidebar(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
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
            col().pad_xy(t.spacing.s3, t.spacing.s3).gap(2.0).child(
                text("weft kit")
                    .font_size(t.text.xl.size)
                    .weight(t.text.weight.bold)
                    .color(c.text_strong),
            ),
        )
        .children(Page::ALL.iter().map(|&p| nav_item(cx, p, p == s.page)))
}

fn content(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let body = match s.page {
        Page::Actions => pages::actions(s, cx),
        Page::Controls => pages::controls(s, cx),
        Page::Feedback => pages::feedback(s, cx),
        Page::Shell => pages::shell(s, cx),
        Page::Chat => pages::chat(s, cx),
        Page::Media => pages::media(s, cx),
        Page::Data => pages::data(s, cx),
    };
    col()
        .key(format!("page-{}", s.page.id()))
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

fn view(s: &Kit, cx: &Cx) -> El<Kit> {
    if s.page == Page::Media && s.media.is_full_window() {
        return pages::full_window(s, cx);
    }
    let t = cx.theme();
    let mut root = row()
        .fill(t.colors.page)
        .pad(12.0)
        .gap(12.0)
        .child(sidebar(s, cx))
        .child(content(s, cx));
    if s.page == Page::Shell {
        root = pages::shell_overlays(root, s, cx);
    }
    root = root.child(pages::toasts(s, cx));
    root
}

fn main() -> Result<(), String> {
    let args = Args::from_env()?;
    args.launch_with("weft kit", (1100.0, 900.0), Kit::new(), view, setup)
}

/// Cmd+F opens the find field of the chat, and what the search finds is told to the page.
fn setup(rt: &mut weft::Runtime<Kit>) {
    rt.set_shortcuts(weft::Shortcuts::new().bind("mod+f", "find", pages::open_find));
    rt.on_find(|s: &mut Kit, st| s.find_status = Some(st.clone()));
    rt.on_recording(|s: &mut Kit, _, ev| {
        s.mic_note = match ev {
            weft::RecordingEvent::Permission(p) => format!("Microphone: {p:?}"),
            weft::RecordingEvent::Started => "Recording".to_string(),
            weft::RecordingEvent::Finished(r) => {
                format!("Recorded {}", weft::format_time(r.duration))
            }
            weft::RecordingEvent::Failed(e) => format!("Not recorded: {e}"),
        };
    });
}
