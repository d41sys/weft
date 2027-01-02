//! The pages of the kit's `devices`: frames of devices and windows around a picture of an app,
//! and the things seen on a phone.

use weft::{
    Align, Builtin, Color, ColorExt, Cx, El, Family, Justify, col, el, icon, row, text, wrap_row,
};
use weft_kit::{
    AppGrid, AppItem, BrowserFrame, BrowserLabels, BrowserStyle, BrowserTab, Button, ButtonSize,
    ButtonVariant, CallScreen, CallScreenAction, CallScreenLabels, CallScreenState, ControlLevel,
    ControlTiles, ControlToggle, Cutout, Delivery, DeviceShowcase, DynamicIsland, EditorFrame,
    Finish, FoldFrame, HandheldFrame, HomeBar, Keypad, KeypadStyle, LaptopFrame, LockButton,
    LockScreen, MessageThread, MessageThreadLabels, MonitorFrame, Notice, NoticeBanner,
    NoticeModel, NowPlaying, NowPlayingLabels, PhoneFrame, PhoneMessage, PhoneStatusBar,
    PhoneStatusLabels, ShareAction, ShareRecipient, ShareSheet, SoftKeyboard, SoftKeyboardLabels,
    SoftTap, TabletFrame, TerminalFrame, Tone, TvFrame, WatchFrame, WatchShape, WindowControls,
    WindowFrame, foundations::tone_ink, track_time,
};

use crate::App;
use crate::doc::{DocPage, Example, note, say, stage_w, with_note};

/// The demo models of these pages.
pub struct State {
    landscape: bool,
    cutout: Cutout,
    finish: Finish,
    folded: bool,
    square_watch: bool,
    tab: usize,
    file: usize,
    notice: bool,
    banner: NoticeModel,
    stack: bool,
    torch: bool,
    camera: bool,
    island: bool,
    wifi: bool,
    flight: bool,
    lock: bool,
    quiet: bool,
    bright: f32,
    volume: f32,
    dialled: String,
    code: String,
    typed: String,
    shift: bool,
    numbers: bool,
    pressed: Option<String>,
    share: bool,
    replied: bool,
    call: CallScreenState,
    muted: bool,
    speaker: bool,
    dial_shown: bool,
    playing: bool,
    position: f32,
}

impl Default for State {
    fn default() -> State {
        State {
            landscape: false,
            cutout: Cutout::Pill,
            finish: Finish::Graphite,
            folded: false,
            square_watch: false,
            tab: 0,
            file: 0,
            notice: true,
            banner: NoticeModel::default(),
            stack: false,
            torch: false,
            camera: false,
            island: false,
            wifi: true,
            flight: false,
            lock: false,
            quiet: false,
            bright: 0.7,
            volume: 0.4,
            dialled: String::new(),
            code: String::new(),
            typed: String::new(),
            shift: false,
            numbers: false,
            pressed: None,
            share: false,
            replied: false,
            call: CallScreenState::Incoming,
            muted: false,
            speaker: false,
            dial_shown: false,
            playing: false,
            position: 72.0,
        }
    }
}

fn time_bar(cx: &Cx, key: &str) -> El<App> {
    PhoneStatusBar::new(
        key.to_string(),
        "9:41",
        PhoneStatusLabels {
            signal: "Signal".into(),
            network: "Wi-Fi".into(),
            battery: "Battery".into(),
            charging: "charging".into(),
        },
    )
    .signal(3)
    .battery(0.72)
    .build(cx)
}

/// A trip planner, the app shown in the frames: one column when narrow, two when wide.
fn planner(cx: &Cx, key: &str, page: &'static str, wide: bool) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let tile = |name: &str, value: &str| {
        col()
            .grow(1.0)
            .gap(2.0)
            .pad(14.0)
            .radius(t.radii.large)
            .fill(c.sunken)
            .child(text(name).font_size(t.text.xs.size).color(c.text_muted))
            .child(
                text(value)
                    .font_size(t.text.xl.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
    };
    let stop = |name: &str, when: &str, color: Color| {
        row()
            .w_full()
            .align(Align::Center)
            .gap(10.0)
            .pad_xy(0.0, 9.0)
            .child(el().size(10.0, 10.0).radius(5.0).fill(color))
            .child(
                text(name)
                    .font_size(t.text.sm.size)
                    .color(c.text_strong)
                    .grow(1.0),
            )
            .child(text(when).font_size(t.text.xs.size).color(c.text_muted))
    };
    let title = col()
        .gap(2.0)
        .child(
            text("Coast weekend")
                .font_size(t.text.xl.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        )
        .child(
            text("Three stops, 214 km")
                .font_size(t.text.sm.size)
                .color(c.text_muted),
        );
    let facts = row()
        .w_full()
        .gap(10.0)
        .child(tile("Driving", "3 h 10"))
        .child(tile("Budget", "€240"));
    let stops = col()
        .w_full()
        .child(stop("Harbour market", "Sat 10:00", c.accent))
        .child(stop("Cliff path", "Sat 15:30", c.success))
        .child(stop("Lighthouse inn", "Sat 19:00", c.warning));
    let go = Button::new(format!("{key}-go"), "Start the trip")
        .variant(ButtonVariant::Primary)
        .on_press(move |s: &mut App, _| say(s, page, "Started the trip"))
        .build(cx);
    let map = el()
        .w_full()
        .grow(1.0)
        .min_h(90.0)
        .radius(t.radii.large)
        .linear_gradient(
            135.0,
            [
                (0.0, c.page.mix(c.accent, 0.3)),
                (1.0, c.page.mix(c.success, 0.3)),
            ],
        );
    if wide {
        row()
            .w_full()
            .h_full()
            .pad(16.0)
            .gap(20.0)
            .child(
                col()
                    .w(300.0)
                    .h_full()
                    .gap(10.0)
                    .child(
                        // On a screen as low as a phone's the stops scroll; the button stays.
                        col()
                            .w_full()
                            .grow(1.0)
                            .h(0.0)
                            .scroll_y()
                            .gap(10.0)
                            .child(title)
                            .child(facts)
                            .child(stops),
                    )
                    .child(go),
            )
            .child(map.h_full().w(0.0))
    } else {
        col()
            .w_full()
            .h_full()
            .scroll_y()
            .pad(20.0)
            .gap(14.0)
            .child(title)
            .child(facts)
            .child(map)
            .child(stops)
            .child(go.w_full())
    }
}

fn chip(id: &str, words: &str, on: bool, f: impl Fn(&mut App) + 'static, cx: &Cx) -> El<App> {
    Button::new(id.to_string(), words.to_string())
        .size(ButtonSize::Small)
        .variant(if on {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Outline
        })
        .on_press(move |s: &mut App, _| f(s))
        .build(cx)
}

fn centred(cx: &Cx, demo: El<App>) -> El<App> {
    col()
        .w(stage_w(cx, 700.0))
        .align(Align::Center)
        .gap(cx.theme().spacing.s4)
        .child(demo)
}

/// A screen of a phone of its own, in a frame that leaves the app the whole of it.
fn on_phone(cx: &Cx, id: &str, screen: El<App>, bleed: bool) -> El<App> {
    centred(
        cx,
        PhoneFrame::new(format!("{id}-phone"), screen)
            .status(time_bar(cx, &format!("{id}-status")))
            .full_bleed(bleed)
            .scale(0.86)
            .build(cx),
    )
}

/// The scale that fits `width` px of design into the stage.
fn fit(cx: &Cx, width: f32) -> f32 {
    (stage_w(cx, 700.0) / width).min(1.0)
}

fn page_of(
    s: &App,
    cx: &Cx,
    id: &'static str,
    title: &str,
    demo: El<App>,
    code: &str,
    idle: &str,
) -> El<App> {
    let demo = with_note(cx, demo, note(s, cx, id, idle));
    DocPage::of(id)
        .example(Example::new(format!("{id}-main"), title, demo).code(code))
        .build(s, cx)
}

fn lines(cx: &Cx, words: &[&str], step: f32) -> El<App> {
    let t = cx.theme();
    // The line keeps its room as the text grows.
    let step = step * t.text.sm.size / 13.0;
    col().children(words.iter().map(|w| {
        col().h(step).justify(Justify::Center).child(
            text(*w)
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(t.colors.text_body),
        )
    }))
}

fn keyboard_labels() -> SoftKeyboardLabels {
    SoftKeyboardLabels {
        name: "Keyboard".into(),
        shift: "Shift".into(),
        delete: "Delete".into(),
        numbers: "123".into(),
        letters: "ABC".into(),
        space: "space".into(),
        enter: "return".into(),
    }
}

fn apps() -> Vec<AppItem> {
    let item = |id: &str, name: &str, glyph: Builtin, hue: u32| {
        AppItem::new(id, name, glyph).color(Color::hex(hue))
    };
    vec![
        item("mail", "Mail", Builtin::Mail, 0x2f6fed).badge(12),
        item("calendar", "Calendar", Builtin::Calendar, 0xd64541),
        item("camera", "Camera", Builtin::Camera, 0x4b5563),
        item("music", "Music", Builtin::Music, 0xb83280),
        item("maps", "Maps", Builtin::Compass, 0x1f8a5b),
        item("notes", "Notes", Builtin::PenLine, 0xc77d0a),
        item("chat", "Chat", Builtin::Message, 0x12805c).badge(3),
        item("books", "Books", Builtin::BookOpen, 0x8b5a2b),
        item("clock", "Clock", Builtin::Clock, 0x1f2937),
        item("weather", "Weather", Builtin::Cloud, 0x0e7490),
    ]
}

fn notices() -> [Notice; 3] {
    [
        Notice::new("train", "Platform change")
            .source("Rail")
            .body("The 10:14 now leaves from platform 3.")
            .time("now")
            .icon(Builtin::Bell),
        Notice::new("mira", "Mira Osei")
            .source("Chat")
            .body("Bring the blue folder if you can.")
            .time("9:30")
            .icon(Builtin::Message),
        Notice::new("rent", "Rent reminder")
            .source("Calendar")
            .body("Due on Friday.")
            .time("8:00")
            .icon(Builtin::Calendar),
    ]
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let st = &s.library.devices;
    let t = cx.theme();
    let c = &t.colors;
    Some(match id {
        "phone-frame" => {
            let options = wrap_row()
                .w_full()
                .justify(Justify::Center)
                .gap(8.0)
                .child(chip(
                    "phone-turn",
                    "Landscape",
                    st.landscape,
                    |s| s.library.devices.landscape ^= true,
                    cx,
                ))
                .child(chip(
                    "phone-pill",
                    "Pill",
                    st.cutout == Cutout::Pill,
                    |s| s.library.devices.cutout = Cutout::Pill,
                    cx,
                ))
                .child(chip(
                    "phone-round",
                    "Round",
                    st.cutout == Cutout::Round,
                    |s| s.library.devices.cutout = Cutout::Round,
                    cx,
                ))
                .child(chip(
                    "phone-silver",
                    "Silver",
                    st.finish == Finish::Silver,
                    |s| s.library.devices.finish = Finish::Silver,
                    cx,
                ))
                .child(chip(
                    "phone-sand",
                    "Sand",
                    st.finish == Finish::Sand,
                    |s| s.library.devices.finish = Finish::Sand,
                    cx,
                ))
                .child(chip(
                    "phone-accent",
                    "Accent",
                    st.finish == Finish::Accent,
                    |s| s.library.devices.finish = Finish::Accent,
                    cx,
                ));
            let mut frame = PhoneFrame::new(
                "phone-demo",
                planner(cx, "phone", "phone-frame", st.landscape),
            )
            .landscape(st.landscape)
            .cutout(st.cutout)
            .finish(st.finish)
            .scale(if st.landscape { 0.85 } else { 0.8 });
            if !st.landscape {
                frame = frame.status(time_bar(cx, "phone-status"));
            }
            page_of(
                s,
                cx,
                "phone-frame",
                "Any view on a phone",
                centred(cx, frame.build(cx)).child(options),
                r#"PhoneFrame::new("phone", view)
    .status(PhoneStatusBar::new("status", "9:41", labels).build(cx))
    .cutout(Cutout::Pill)
    .finish(Finish::Silver)
    .scale(0.8)
    .build(cx)"#,
                "What is inside keeps its own names and keys",
            )
        }
        "tablet-frame" => page_of(
            s,
            cx,
            "tablet-frame",
            "Lying down",
            centred(
                cx,
                TabletFrame::new("tablet-demo", planner(cx, "tablet", "tablet-frame", true))
                    .landscape(true)
                    .scale(fit(cx, 852.0))
                    .build(cx),
            ),
            r#"TabletFrame::new("tablet", view).landscape(true).scale(0.8).build(cx)"#,
            "Press the button on the screen",
        ),
        "laptop-frame" => page_of(
            s,
            cx,
            "laptop-frame",
            "A wide view",
            centred(
                cx,
                LaptopFrame::new("laptop-demo", planner(cx, "laptop", "laptop-frame", true))
                    .scale(fit(cx, 1100.0))
                    .build(cx),
            ),
            r#"LaptopFrame::new("laptop", view).scale(0.6).build(cx)"#,
            "Press the button on the screen",
        ),
        "monitor-frame" => page_of(
            s,
            cx,
            "monitor-frame",
            "On a stand",
            centred(
                cx,
                MonitorFrame::new(
                    "monitor-demo",
                    planner(cx, "monitor", "monitor-frame", true),
                )
                .scale(fit(cx, 990.0))
                .build(cx),
            ),
            r#"MonitorFrame::new("monitor", view).finish(Finish::Silver).scale(0.6).build(cx)"#,
            "Press the button on the screen",
        ),
        "watch-frame" => {
            let face = col()
                .w_full()
                .h_full()
                .align(Align::Center)
                .justify(Justify::Center)
                .gap(4.0)
                .fill(Color::BLACK)
                .child(
                    text("RUN")
                        .font_size(12.0)
                        .color(Color::hex(0x4ade80))
                        .weight(700),
                )
                .child(text("5.42").font_size(56.0).weight(600).color(Color::WHITE))
                .child(
                    text("km · 31:08")
                        .font_size(14.0)
                        .color(Color::WHITE.with_alpha(0.65)),
                );
            let shape = if st.square_watch {
                WatchShape::Square
            } else {
                WatchShape::Round
            };
            page_of(
                s,
                cx,
                "watch-frame",
                "A face of its own",
                centred(
                    cx,
                    WatchFrame::new("watch-demo", face).shape(shape).build(cx),
                )
                .child(chip(
                    "watch-square",
                    "Square",
                    st.square_watch,
                    |s| s.library.devices.square_watch ^= true,
                    cx,
                )),
                r#"WatchFrame::new("watch", face).shape(WatchShape::Round).build(cx)"#,
                "A round face cuts the corners",
            )
        }
        "tv-frame" => page_of(
            s,
            cx,
            "tv-frame",
            "Across the room",
            centred(
                cx,
                TvFrame::new("tv-demo", planner(cx, "tv", "tv-frame", true))
                    .scale(fit(cx, 974.0))
                    .build(cx),
            ),
            r#"TvFrame::new("tv", view).scale(0.6).build(cx)"#,
            "Press the button on the screen",
        ),
        "fold-frame" => page_of(
            s,
            cx,
            "fold-frame",
            "Open and shut",
            centred(
                cx,
                FoldFrame::new("fold-demo", planner(cx, "fold", "fold-frame", false))
                    .open(!st.folded)
                    .scale(fit(cx, 684.0).min(0.68))
                    .build(cx),
            )
            .child(chip(
                "fold-shut",
                "Shut",
                st.folded,
                |s| s.library.devices.folded ^= true,
                cx,
            )),
            r#"FoldFrame::new("fold", view).open(!shut).scale(0.7).build(cx)"#,
            "Open shows one screen across both halves",
        ),
        "handheld-frame" => page_of(
            s,
            cx,
            "handheld-frame",
            "Between two grips",
            centred(
                cx,
                HandheldFrame::new(
                    "handheld-demo",
                    planner(cx, "handheld", "handheld-frame", true),
                )
                .scale(fit(cx, 900.0))
                .build(cx),
            ),
            r#"HandheldFrame::new("handheld", view).scale(0.75).build(cx)"#,
            "The pad and buttons are for show",
        ),
        "device-showcase" => page_of(
            s,
            cx,
            "device-showcase",
            "One view, two sizes",
            centred(
                cx,
                DeviceShowcase::new(
                    "showcase-demo",
                    planner(cx, "showcase-wide", "device-showcase", true),
                    planner(cx, "showcase-narrow", "device-showcase", false),
                )
                .status(time_bar(cx, "showcase-status"))
                .scale(fit(cx, DeviceShowcase::<App>::outer().0))
                .build(cx),
            ),
            r#"DeviceShowcase::new("show", view(wide), view(narrow)).scale(0.6).build(cx)"#,
            "Both screens are live",
        ),
        "browser-frame" => {
            let labels = BrowserLabels {
                tabs: "Tabs".into(),
                back: "Back".into(),
                forward: "Forward".into(),
                reload: "Reload".into(),
                address: "Address".into(),
            };
            let pages = [
                ("trip", "Coast weekend"),
                ("list", "Packing list"),
                ("map", "Map"),
            ];
            let example = |key: &'static str, title: &'static str, style: BrowserStyle| {
                let frame = BrowserFrame::new(
                    format!("{key}-window"),
                    format!("plans.example/{}", pages[st.tab].0),
                    labels.clone(),
                    planner(cx, key, "browser-frame", true),
                )
                .style(style)
                .tabs(pages.map(|(id, name)| BrowserTab::new(id, name)), st.tab)
                .on_tab(move |s: &mut App, _, id| {
                    s.library.devices.tab = pages.iter().position(|p| p.0 == id).unwrap_or(0);
                    say(s, "browser-frame", format!("Opened {id}"));
                })
                .on_back(|s: &mut App, _| say(s, "browser-frame", "Went back"))
                .on_reload(|s: &mut App, _| say(s, "browser-frame", "Reloaded"))
                .size(820.0, 460.0)
                .scale(fit(cx, 820.0))
                .build(cx);
                let demo = with_note(
                    cx,
                    centred(cx, frame),
                    if key == "browser" {
                        note(s, cx, "browser-frame", "Press a tab")
                    } else {
                        el()
                    },
                );
                Example::new(key, title, demo)
            };
            DocPage::of("browser-frame")
                .example(
                    example("browser", "A tab strip", BrowserStyle::Tabbed).code(
                        r#"BrowserFrame::new("web", "plans.example/trip", labels, view)
    .tabs([BrowserTab::new("trip", "Coast weekend")], 0)
    .on_tab(|s, _, id| s.tab = id)
    .on_back(|s, _| s.back())
    .size(820.0, 460.0)
    .build(cx)"#,
                    ),
                )
                .example(example("compact", "One bar", BrowserStyle::Compact))
                .example(example(
                    "minimal",
                    "The address alone",
                    BrowserStyle::Minimal,
                ))
                .build(s, cx)
        }
        "window-frame" => {
            let example = |key: &'static str, title: &'static str, kind: WindowControls| {
                let frame = WindowFrame::new(
                    format!("{key}-window"),
                    planner(cx, key, "window-frame", true),
                )
                .title("Coast weekend")
                .controls(kind)
                .size(720.0, 340.0)
                .scale(fit(cx, 720.0))
                .build(cx);
                Example::new(key, title, centred(cx, frame))
            };
            DocPage::of("window-frame")
                .example(
                    example("window", "Dots at the start", WindowControls::DotsStart).code(
                        r#"WindowFrame::new("win", view)
    .title("Coast weekend")
    .controls(WindowControls::DotsStart)
    .build(cx)"#,
                    ),
                )
                .example(example(
                    "squares",
                    "Squares at the end",
                    WindowControls::SquaresEnd,
                ))
                .example(example(
                    "circles",
                    "Circles at the end",
                    WindowControls::CirclesEnd,
                ))
                .build(s, cx)
        }
        "terminal-frame" => page_of(
            s,
            cx,
            "terminal-frame",
            "A build log",
            centred(
                cx,
                TerminalFrame::new(
                    "terminal-demo",
                    lines(
                        cx,
                        &[
                            "$ make report",
                            "reading 214 rows from trips.csv",
                            "drawing 3 charts",
                            "wrote report.pdf (182 KB)",
                            "$ ▍",
                        ],
                        20.0,
                    ),
                )
                .title("trips · shell")
                .size(620.0, 240.0)
                .scale(fit(cx, 620.0))
                .build(cx),
            ),
            r#"TerminalFrame::new("term", lines).title("trips · shell").build(cx)"#,
            "",
        ),
        "editor-frame" => {
            let files = ["plan.py", "costs.py", "README"];
            let side = col()
                .gap(2.0)
                .children(files.iter().enumerate().map(|(i, f)| {
                    text(*f)
                        .font_size(t.text.xs.size)
                        .color(if i == st.file {
                            c.text_strong
                        } else {
                            c.text_muted
                        })
                        .pad_xy(8.0, 4.0)
                }));
            let source = lines(
                cx,
                &[
                    "def total(stops):",
                    "    cost = 0",
                    "    for stop in stops:",
                    "        cost += stop.price",
                    "    return cost",
                    "",
                    "print(total(load()))",
                ],
                20.0,
            );
            page_of(
                s,
                cx,
                "editor-frame",
                "A project",
                centred(
                    cx,
                    EditorFrame::new("editor-demo", source)
                        .title("coast-weekend")
                        .tabs(files.map(|f| BrowserTab::new(f, f)), st.file)
                        .on_tab(move |s: &mut App, _, id| {
                            s.library.devices.file =
                                files.iter().position(|f| *f == id).unwrap_or(0);
                            say(s, "editor-frame", format!("Opened {id}"));
                        })
                        .side(side)
                        .line_numbers(7)
                        .footer(["main", "Ln 4, Col 9", "Python"])
                        .size(700.0, 300.0)
                        .scale(fit(cx, 700.0))
                        .build(cx),
                ),
                r#"EditorFrame::new("ed", source)
    .tabs([BrowserTab::new("plan", "plan.py")], 0)
    .side(files)
    .line_numbers(7)
    .footer(["main", "Python"])
    .build(cx)"#,
                "Press a tab",
            )
        }
        "phone-status-bar" => {
            let labels = PhoneStatusLabels {
                signal: "Signal".into(),
                network: "Network".into(),
                battery: "Battery".into(),
                charging: "charging".into(),
            };
            let strip = |bar: El<App>| {
                col()
                    .w(stage_w(cx, 320.0))
                    .h(44.0)
                    .justify(Justify::Center)
                    .radius(t.radii.large)
                    .fill(c.sunken)
                    .child(bar)
            };
            let demo = col()
                .gap(10.0)
                .align(Align::Center)
                .child(strip(time_bar(cx, "status-wifi")))
                .child(strip(
                    PhoneStatusBar::new("status-cell", "23:08", labels.clone())
                        .network("5G")
                        .signal(2)
                        .battery(0.14)
                        .build(cx),
                ))
                .child(strip(
                    PhoneStatusBar::new("status-charge", "7:00", labels)
                        .battery(0.46)
                        .charging(true)
                        .build(cx),
                ))
                .child(
                    HomeBar::new("home-bar")
                        .on_press("Home", |s: &mut App, _| {
                            say(s, "phone-status-bar", "Went home")
                        })
                        .build(cx),
                );
            page_of(
                s,
                cx,
                "phone-status-bar",
                "Signs and the way home",
                centred(cx, demo),
                r#"PhoneStatusBar::new("status", "9:41", labels)
    .signal(3)
    .network("5G")
    .battery(0.72)
    .charging(true)
    .build(cx)
HomeBar::new("home").on_press("Home", |s, _| s.go_home()).build(cx)"#,
                "Press the home bar",
            )
        }
        "lock-screen" => {
            let screen = LockScreen::new("lock", "9:41", "Wednesday 23 December")
                .notices(notices())
                .stacked(
                    st.stack,
                    "Show all notices",
                    "Show less",
                    |s: &mut App, _, on| s.library.devices.stack = on,
                )
                .buttons(
                    LockButton::new("torch", "Torch", Builtin::Zap).on(st.torch),
                    LockButton::new("camera", "Camera", Builtin::Camera).on(st.camera),
                )
                .on_button(|s: &mut App, _, id| {
                    let d = &mut s.library.devices;
                    let on = if id == "torch" {
                        &mut d.torch
                    } else {
                        &mut d.camera
                    };
                    *on ^= true;
                    let words = format!("{id} {}", if *on { "on" } else { "off" });
                    say(s, "lock-screen", words);
                })
                .build(cx);
            page_of(
                s,
                cx,
                "lock-screen",
                "Stacked notices",
                on_phone(cx, "lock", screen, true),
                r#"LockScreen::new("lock", "9:41", "Wednesday 23 December")
    .notices(notices)
    .stacked(s.open, "Show all", "Show less", |s, _, on| s.open = on)
    .buttons(torch, camera)
    .on_button(|s, _, id| s.switch(id))
    .build(cx)"#,
                "Press the stack",
            )
        }
        "notice-banner" => {
            let [first, ..] = notices();
            let banner = NoticeBanner::new("banner", st.notice.then_some(first))
                .bind(&st.banner, |s: &mut App| &mut s.library.devices.banner)
                .on_dismiss("Dismiss", |s: &mut App, _, _| {
                    s.library.devices.notice = false;
                    say(s, "notice-banner", "Dismissed");
                })
                .on_open(|s: &mut App, _, id| say(s, "notice-banner", format!("Opened {id}")))
                .build(cx);
            let screen = col()
                .w_full()
                .h_full()
                .pad_xy(0.0, 6.0)
                .child(banner)
                .child(el().grow(1.0))
                .child(
                    row()
                        .w_full()
                        .justify(Justify::Center)
                        .pad(24.0)
                        .child(chip(
                            "banner-send",
                            "Send a notice",
                            false,
                            |s| s.library.devices.notice = true,
                            cx,
                        )),
                );
            page_of(
                s,
                cx,
                "notice-banner",
                "Swipe it up, or press Escape",
                on_phone(cx, "banner", screen, false),
                r#"NoticeBanner::new("banner", s.notice.clone())
    .bind(&s.banner, |s| &mut s.banner)
    .on_dismiss("Dismiss", |s, _, _| s.notice = None)
    .on_open(|s, _, id| s.open(id))
    .build(cx)"#,
                "Waiting",
            )
        }
        "dynamic-island" => {
            let island = DynamicIsland::new("island", "Pasta timer", st.island)
                .compact(|cx| {
                    let t = cx.theme();
                    (
                        icon(Builtin::Clock)
                            .size(16.0)
                            .color(tone_ink(t, Tone::Warning))
                            .el(),
                        text("04:12")
                            .font_size(t.text.sm.size)
                            .color(tone_ink(t, Tone::Warning))
                            .weight(600),
                    )
                })
                .panel(|cx| {
                    let t = cx.theme();
                    col()
                        .gap(10.0)
                        .child(
                            text("Pasta timer")
                                .font_size(t.text.xs.size)
                                .color(t.colors.text_muted),
                        )
                        .child(text("04:12").font_size(34.0).weight(600))
                        .child(
                            Button::new("island-stop", "Stop timer")
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Primary)
                                .on_press(|s: &mut App, _| {
                                    s.library.devices.island = false;
                                    say(s, "dynamic-island", "Stopped the timer");
                                })
                                .build(cx),
                        )
                })
                .on_change(|s: &mut App, _, on| s.library.devices.island = on)
                .build(cx);
            let screen = col()
                .w_full()
                .h_full()
                .align(Align::Center)
                .pad_xy(0.0, 8.0)
                .child(island);
            page_of(
                s,
                cx,
                "dynamic-island",
                "Press the pill; Escape shuts it",
                // The island is the phone's own cutout.
                centred(
                    cx,
                    PhoneFrame::new("island-phone", screen)
                        .status(time_bar(cx, "island-status"))
                        .cutout(Cutout::None)
                        .scale(0.86)
                        .build(cx),
                ),
                r#"DynamicIsland::new("timer", "Pasta timer", s.open)
    .compact(|cx| (clock(cx), time_left(cx)))
    .panel(|cx| panel(cx))
    .on_change(|s, _, on| s.open = on)
    .build(cx)"#,
                "",
            )
        }
        "app-grid" => {
            let mut all = apps();
            let dock = vec![
                AppItem::new("phone", "Phone", Builtin::Phone).color(Color::hex(0x16803c)),
                AppItem::new("web", "Web", Builtin::Globe).color(Color::hex(0x2563eb)),
                all.swap_remove(6),
                all.swap_remove(3),
            ];
            let grid = AppGrid::new("home", "Apps", all)
                .dock(dock)
                .on_open(|s: &mut App, _, id| say(s, "app-grid", format!("Opened {id}")))
                .build(cx);
            page_of(
                s,
                cx,
                "app-grid",
                "Arrows walk the icons",
                on_phone(cx, "apps", grid, false),
                r#"AppGrid::new("home", "Apps", [
    AppItem::new("mail", "Mail", Builtin::Mail).color(blue).badge(12),
])
.dock(dock)
.on_open(|s, _, id| s.open(id))
.build(cx)"#,
                "Press an app",
            )
        }
        "control-tiles" => {
            let tiles = ControlTiles::new("controls", "Quick controls")
                .toggle(ControlToggle::new(
                    "flight",
                    "Flight mode",
                    Builtin::Send,
                    st.flight,
                ))
                .toggle(ControlToggle::new("wifi", "Wi-Fi", Builtin::Wifi, st.wifi))
                .toggle(ControlToggle::new(
                    "lock",
                    "Turn lock",
                    Builtin::Lock,
                    st.lock,
                ))
                .toggle(ControlToggle::new(
                    "quiet",
                    "Quiet",
                    Builtin::Moon,
                    st.quiet,
                ))
                .level(ControlLevel::new(
                    "bright",
                    "Brightness",
                    Builtin::Sun,
                    st.bright,
                ))
                .level(ControlLevel::new(
                    "volume",
                    "Volume",
                    Builtin::Volume,
                    st.volume,
                ))
                .on_toggle(|s: &mut App, _, (id, on)| {
                    let d = &mut s.library.devices;
                    match id.as_str() {
                        "flight" => d.flight = on,
                        "wifi" => d.wifi = on,
                        "lock" => d.lock = on,
                        _ => d.quiet = on,
                    }
                    say(
                        s,
                        "control-tiles",
                        format!("{id} {}", if on { "on" } else { "off" }),
                    );
                })
                .on_level(|s: &mut App, _, (id, v)| {
                    let d = &mut s.library.devices;
                    if id == "bright" {
                        d.bright = v;
                    } else {
                        d.volume = v;
                    }
                    say(s, "control-tiles", format!("{id} {}%", (v * 100.0).round()));
                })
                .build(cx);
            page_of(
                s,
                cx,
                "control-tiles",
                "Switches and two sliders",
                centred(cx, tiles.align_self(Align::Center)),
                r#"ControlTiles::new("controls", "Quick controls")
    .toggle(ControlToggle::new("wifi", "Wi-Fi", Builtin::Wifi, s.wifi))
    .level(ControlLevel::new("volume", "Volume", Builtin::Volume, s.volume))
    .on_toggle(|s, _, (id, on)| s.switch(id, on))
    .on_level(|s, _, (id, value)| s.set(id, value))
    .build(cx)"#,
                "Drag a slider, or use the arrows",
            )
        }
        "keypad" => {
            let shown = |words: String| text(words).font_size(26.0).color(c.text_strong).h(34.0);
            let dial = col()
                .align(Align::Center)
                .gap(14.0)
                .child(shown(st.dialled.clone()).key("dialled"))
                .child(
                    Keypad::new("dial", "Dial pad")
                        .on_key(|s: &mut App, _, ch| {
                            if s.library.devices.dialled.len() < 14 {
                                s.library.devices.dialled.push(ch);
                            }
                        })
                        .build(cx),
                );
            let pass = col()
                .align(Align::Center)
                .gap(14.0)
                .child(shown("•".repeat(st.code.chars().count())).key("coded"))
                .child(
                    Keypad::new("pass", "Passcode")
                        .style(KeypadStyle::Passcode)
                        .on_key(|s: &mut App, _, ch| {
                            if s.library.devices.code.len() < 6 {
                                s.library.devices.code.push(ch);
                            }
                        })
                        .on_delete("Delete", |s: &mut App, _| {
                            s.library.devices.code.pop();
                        })
                        .build(cx),
                );
            DocPage::of("keypad")
                .example(
                    Example::new("keypad-main", "Dialling", centred(cx, dial)).code(
                        r#"Keypad::new("dial", "Dial pad")
    .on_key(|s, _, key| s.number.push(key))
    .build(cx)"#,
                    ),
                )
                .example(
                    Example::new("keypad-pass", "Passcode", centred(cx, pass)).code(
                        r#"Keypad::new("pass", "Passcode")
    .style(KeypadStyle::Passcode)
    .on_key(|s, _, key| s.code.push(key))
    .on_delete("Delete", |s, _| { s.code.pop(); })
    .build(cx)"#,
                    ),
                )
                .build(s, cx)
        }
        "soft-keyboard" => {
            let field = row()
                .w(stage_w(cx, 320.0))
                .h(40.0)
                .align(Align::Center)
                .pad_xy(14.0, 0.0)
                .radius(t.radii.medium)
                .border(1.0, c.line)
                .child(text(format!("{}▏", st.typed)).color(c.text_strong));
            let board = SoftKeyboard::new("keys", keyboard_labels())
                .shift(st.shift)
                .numbers(st.numbers)
                .pressed(st.pressed.as_deref())
                .on_tap(|s: &mut App, _, tap| {
                    let d = &mut s.library.devices;
                    d.pressed = None;
                    match tap {
                        SoftTap::Text(words) => {
                            if d.typed.len() < 28 {
                                d.typed.push_str(&words);
                            }
                            d.pressed = Some(words);
                            d.shift = false;
                        }
                        SoftTap::Space => d.typed.push(' '),
                        SoftTap::Delete => {
                            d.typed.pop();
                        }
                        SoftTap::Shift => d.shift ^= true,
                        SoftTap::Layer => d.numbers ^= true,
                        SoftTap::Enter => {
                            let words = format!("Sent “{}”", d.typed);
                            d.typed.clear();
                            say(s, "soft-keyboard", words);
                        }
                    }
                })
                .build(cx);
            page_of(
                s,
                cx,
                "soft-keyboard",
                "Tap, or type while it has the focus",
                centred(cx, field).child(board.radius(t.radii.large)),
                r#"SoftKeyboard::new("keys", labels)
    .shift(s.shift)
    .numbers(s.numbers)
    .pressed(s.last.as_deref())
    .on_tap(|s, _, tap| s.apply(tap))
    .build(cx)"#,
                "Return sends",
            )
        }
        "share-sheet" => {
            let sheet = ShareSheet::new("share", st.share, "Harbour at dawn")
                .detail("Photo, 2.4 MB")
                .targets([
                    ShareRecipient::new("mira", "Mira", "MO"),
                    ShareRecipient::new("jonas", "Jonas", "JK"),
                    ShareRecipient::new("team", "Studio", "ST"),
                    ShareRecipient::new("ana", "Ana", "AP"),
                ])
                .actions([
                    ShareAction::new("copy", "Copy link", Builtin::Link),
                    ShareAction::new("save", "Save to files", Builtin::Download),
                    ShareAction::new("print", "Print", Builtin::Printer),
                ])
                .on_close("Close", |s: &mut App, a| {
                    s.library.devices.share = false;
                    a.focus("share-open");
                })
                .on_pick(|s: &mut App, _, id| {
                    s.library.devices.share = false;
                    say(s, "share-sheet", format!("Picked {id}"));
                })
                .build(cx);
            let screen = col()
                .w_full()
                .h_full()
                .child(
                    col()
                        .w_full()
                        .h_full()
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .child(
                            Button::new("share-open", "Share photo")
                                .on_press(|s: &mut App, a| {
                                    s.library.devices.share = true;
                                    a.focus("share:mira");
                                })
                                .build(cx),
                        ),
                )
                .child(sheet);
            page_of(
                s,
                cx,
                "share-sheet",
                "Send a photo on",
                on_phone(cx, "share", screen, true),
                r#"ShareSheet::new("share", s.open, "Harbour at dawn")
    .targets([ShareRecipient::new("mira", "Mira", "MO")])
    .actions([ShareAction::new("copy", "Copy link", Builtin::Link)])
    .on_close("Close", |s, _| s.open = false)
    .on_pick(|s, _, id| s.send(id))
    .build(cx)"#,
                "Open it",
            )
        }
        "message-thread" => {
            let mut messages = vec![
                PhoneMessage::theirs("a", "Are we still on for Saturday?"),
                PhoneMessage::mine("b", "Yes! I booked the inn."),
                PhoneMessage::mine("c", "Table is at seven.").delivery(Delivery::Delivered),
            ];
            if st.replied {
                messages[2] =
                    PhoneMessage::mine("c", "Table is at seven.").delivery(Delivery::Read);
                messages.push(PhoneMessage::theirs("d", "Lovely."));
                messages.push(PhoneMessage::theirs("e", "I will bring the map."));
            }
            let thread = MessageThread::new(
                "thread",
                MessageThreadLabels {
                    name: "Chat with Mira".into(),
                    me: "You".into(),
                    them: "Mira".into(),
                    sent: "Sent".into(),
                    delivered: "Delivered".into(),
                    read: "Read".into(),
                    typing: "Mira is typing".into(),
                },
                messages,
            )
            .typing(!st.replied)
            .build(cx);
            let screen = col()
                .w_full()
                .h_full()
                .child(
                    col().w_full().align(Align::Center).gap(2.0).pad(8.0).child(
                        text("Mira Osei")
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    ),
                )
                .child(el().w_full().h(1.0).fill(c.line))
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .justify(Justify::End)
                        .child(thread),
                )
                .child(
                    row()
                        .w_full()
                        .justify(Justify::Center)
                        .pad(10.0)
                        .child(chip(
                            "thread-reply",
                            "Get a reply",
                            false,
                            |s| s.library.devices.replied = true,
                            cx,
                        )),
                );
            page_of(
                s,
                cx,
                "message-thread",
                "Bubbles, delivery, typing",
                on_phone(cx, "thread", screen, false),
                r#"MessageThread::new("chat", labels, [
    PhoneMessage::theirs("a", "Still on?"),
    PhoneMessage::mine("b", "Yes!").delivery(Delivery::Read),
])
.typing(s.writing)
.build(cx)"#,
                "",
            )
        }
        "call-screen" => {
            let status = match st.call {
                CallScreenState::Incoming => "Mobile · ringing".to_string(),
                CallScreenState::Active => track_time(134.0),
            };
            let call = CallScreen::new(
                "call",
                "Jonas Keller",
                "JK",
                status,
                CallScreenLabels {
                    mute: "Mute".into(),
                    keypad: "Keypad".into(),
                    speaker: "Speaker".into(),
                    end: "End".into(),
                    accept: "Accept".into(),
                    decline: "Decline".into(),
                },
            )
            .state(st.call)
            .muted(st.muted)
            .keypad(st.dial_shown)
            .speaker(st.speaker)
            .on_action(|s: &mut App, _, action| {
                let d = &mut s.library.devices;
                match action {
                    CallScreenAction::Mute(on) => d.muted = on,
                    CallScreenAction::Keypad(on) => d.dial_shown = on,
                    CallScreenAction::Speaker(on) => d.speaker = on,
                    CallScreenAction::Accept => d.call = CallScreenState::Active,
                    CallScreenAction::End => d.call = CallScreenState::Incoming,
                }
                say(s, "call-screen", format!("{action:?}"));
            })
            .build(cx);
            page_of(
                s,
                cx,
                "call-screen",
                "Take it, then mute or end",
                on_phone(cx, "call", call, true),
                r#"CallScreen::new("call", "Jonas Keller", "JK", "02:14", labels)
    .state(CallScreenState::Active)
    .muted(s.muted)
    .on_action(|s, _, action| s.apply(action))
    .build(cx)"#,
                "Ringing",
            )
        }
        "now-playing" => {
            let player = NowPlaying::new(
                "player",
                "Low Tide",
                "The Quiet Harbours",
                NowPlayingLabels {
                    play: "Play".into(),
                    pause: "Pause".into(),
                    previous: "Previous".into(),
                    next: "Next".into(),
                    position: "Position".into(),
                },
            )
            .progress(st.position, 224.0)
            .playing(st.playing)
            .on_play(|s: &mut App, _, on| {
                s.library.devices.playing = on;
                say(s, "now-playing", if on { "Playing" } else { "Paused" });
            })
            .on_skip(|s: &mut App, _, by| {
                s.library.devices.position = 0.0;
                say(s, "now-playing", if by < 0 { "Previous" } else { "Next" });
            })
            .on_seek(|s: &mut App, _, to| {
                s.library.devices.position = to;
                say(s, "now-playing", format!("At {}", track_time(to)));
            })
            .build(cx);
            page_of(
                s,
                cx,
                "now-playing",
                "A player",
                on_phone(cx, "playing", player, false),
                r#"NowPlaying::new("player", "Low Tide", "The Quiet Harbours", labels)
    .cover(image(&art))
    .progress(s.at, 224.0)
    .playing(s.playing)
    .on_play(|s, _, on| s.playing = on)
    .on_seek(|s, _, at| s.at = at)
    .build(cx)"#,
                "Press play",
            )
        }
        _ => return None,
    })
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}
