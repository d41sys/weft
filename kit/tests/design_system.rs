//! Integration tests verifying every Phase 6 design-system component mounts, lays out, and
//! responds to pointer/keyboard interaction inside a live `weft::Runtime`.

use weft::{
    Builtin, Color, ColorExt, CornerStyle, Cx, Density, El, KeyEvent, Mods, Picture, Point,
    Runtime, ScrollState, Size, Theme, col, move_item, text,
};
use weft_kit::{
    Accordion, AccordionItem, AlertDialog, AspectRatio, AvatarGroup, Banner, BarChart, BarPoint,
    ButtonGroup, CalendarMonth, Carousel, CodeEditor, Collapsible, ColorPicker, Command,
    CommandGroup, CommandItem, CommandModel, CopyButton, DatePicker, DatePickerModel,
    DateTimeField, DateTimeValue, DateValue, DisclosureState, Divider, Edge, Grip, Hsv, ImageZoom,
    IndentStyle, InputOtp, InputOtpModel, Kbd, KbdVariant, LineChart, LineSeries, List, ListItem,
    ListNav, Note, NoteStepStatus, Pagination, PopupItem, PopupList, ProgressCircle, RangeSlider,
    RangeSliderModel, Rating, RollingText, RovingAxis, RovingFocus, RovingOutcome, ScrollBar,
    SettingsCard, SettingsRow, Sheet, ShortcutChord, ShortcutRecorder, ShortcutRecorderModel,
    Skeleton, SortableItem, SortableList, Spinner, Split, SplitAxis, StatCard, StepItem, StepState,
    Steps, Swatch, SwatchPicker, TextInput, Textarea, TimeField, TimeValue, Toggle, ToggleGroup,
    ToggleGroupItem, Tone, Tooltip, TooltipModel, WindowTitlebar, ZoomPan, ZoomPanModel,
};

struct State {
    collapsible_open: bool,
    accordion_open: Vec<String>,
    selected_row: usize,
    counter: u32,
    range: RangeSliderModel,
    color: Hsv,
    date: DatePickerModel,
    time: TimeValue,
    dt: DateTimeValue,
    shortcut: ShortcutRecorderModel,
    code: String,
    order: Vec<&'static str>,
    zoom: ZoomPanModel,
    img_zoom: ZoomPanModel,
    img_closed: bool,
    split_ratio: f32,
    popup_open: bool,
    popup_picked: Option<String>,
    picture: Picture,
    tip: TooltipModel,
    toggle_on: bool,
    tgroup: Vec<String>,
    otp: InputOtpModel,
    cmd: CommandModel,
    cmd_ran: Option<String>,
    page_num: usize,
    slide: usize,
    stars: u8,
    copied: bool,
    alert_open: bool,
    drawer_open: bool,
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let mut list = List::new("demo-list", "Items");
    for (i, name) in ["Alpha", "Beta", "Gamma"].iter().enumerate() {
        list = list.item(
            ListItem::new(format!("r{i}"), *name)
                .icon(Builtin::Zap)
                .selected(s.selected_row == i)
                .on_press(move |st: &mut State, _| st.selected_row = i),
        );
    }

    let mut sortable = SortableList::new("demo-sort", "Order").on_move(|st: &mut State, mv| {
        move_item(&mut st.order, mv.from, mv.to);
    });
    for &item in &s.order {
        sortable = sortable.item(SortableItem::new(item, item));
    }

    let mut root = col()
        .w_full()
        .gap(8.0)
        .child(
            WindowTitlebar::new("tb", "Weft Design System")
                .subtitle("Clean")
                .build(cx),
        )
        .child(Divider::horizontal().label("Display").build(cx))
        .child(Grip::vertical().build(cx))
        .child(Kbd::new(["⌘", "K"]).variant(KbdVariant::Boxed).build(cx))
        .child(
            Collapsible::new("col1", "Details", s.collapsible_open)
                .body(text("Expanded body"))
                .on_toggle(|st: &mut State, _, on| st.collapsible_open = on)
                .build(cx),
        )
        .child(
            Accordion::new("acc", s.accordion_open.iter().cloned())
                .item(AccordionItem::new("a", "First", text("One")))
                .item(AccordionItem::new("b", "Second", text("Two")))
                .on_toggle(|st: &mut State, _, id| {
                    if let Some(pos) = st.accordion_open.iter().position(|x| x == &id) {
                        st.accordion_open.remove(pos);
                    } else {
                        st.accordion_open.push(id);
                    }
                })
                .build(cx),
        )
        .child(list.build(cx))
        .child(
            RollingText::new("roll", format!("{}", s.counter))
                .bold()
                .build(cx),
        )
        .child(
            ProgressCircle::new("pc", "Sync")
                .value(Some(0.72))
                .show_value(true)
                .build(cx),
        )
        .child(Spinner::dots("ld", "Working").build(cx))
        .child(Skeleton::text(2).build(cx))
        .child(
            Tooltip::new("tip", text("Hover target"), "More info")
                .bind(&s.tip, |st: &mut State| &mut st.tip)
                .open(true)
                .build(cx),
        )
        .child(
            ScrollBar::vertical(
                "sb",
                ScrollState {
                    offset: Point::new(0.0, 50.0),
                    content: Size::new(200.0, 600.0),
                    viewport: Size::new(200.0, 200.0),
                    at_end: false,
                },
            )
            .build(cx),
        )
        .child(
            RangeSlider::new("rs", "Range")
                .range(0.0, 100.0)
                .bind(&s.range, |st: &mut State| &mut st.range)
                .build(cx),
        )
        .child(
            ColorPicker::new("cp", "Accent", s.color)
                .alpha(true)
                .on_change(|st: &mut State, _, c| st.color = c)
                .build(cx),
        )
        .child(
            CalendarMonth::new("cal", 2026, 12)
                .selected(Some(s.date.value()))
                .today(Some(DateValue::new(2026, 12, 4)))
                .on_select(|st: &mut State, _, d| st.date.select(d))
                .build(cx),
        )
        .child(
            DatePicker::new("dp", "Date", &s.date, |st: &mut State| &mut st.date)
                .today(DateValue::new(2026, 12, 4))
                .build(cx),
        )
        .child(
            TimeField::new("tf", "Time", s.time)
                .twelve_hour("AM", "PM")
                .show_seconds(true)
                .on_change(|st: &mut State, _, t| st.time = t)
                .build(cx),
        )
        .child(
            DateTimeField::new("dtf", "Schedule", s.dt)
                .on_change(|st: &mut State, _, v| st.dt = v)
                .build(cx),
        )
        .child(
            ShortcutRecorder::new("sr", "Command", &s.shortcut, |st: &mut State| {
                &mut st.shortcut
            })
            .build(cx),
        )
        .child(
            BarChart::new(
                "bc",
                "Latency",
                [BarPoint::new("Weft", 1.1), BarPoint::new("Other", 4.5)],
            )
            .tone(Tone::Accent)
            .build(cx),
        )
        .child(
            LineChart::new(
                "lc",
                "Trend",
                [LineSeries::new("FPS", [118.0, 120.0, 119.5, 120.0]).area(true)],
            )
            .x_labels(["0s", "1s", "2s", "3s"])
            .build(cx),
        )
        .child(
            CodeEditor::new("ce", "Snippet", s.code.clone())
                .language("rust")
                .indent(IndentStyle::Spaces(4))
                .read_only(true)
                .build(cx),
        )
        .child(sortable.build(cx))
        .child(
            ZoomPan::new(
                "zp",
                "Canvas",
                &s.zoom,
                |st: &mut State| &mut st.zoom,
                text("Node"),
            )
            .build(cx),
        )
        .child(
            Split::ratio("sp", s.split_ratio, text("Left pane"), text("Right pane"))
                .axis(SplitAxis::Horizontal)
                .on_change(|st: &mut State, _, r| st.split_ratio = r)
                .build(cx)
                .h(80.0),
        )
        .child(
            Note::new("note")
                .markdown("Structured **status** update.")
                .facts([("Renderer", "Metal"), ("Crates", "151")])
                .steps([
                    (NoteStepStatus::Done, "Audit", Some("complete".into())),
                    (NoteStepStatus::Active, "Verify", None),
                ])
                .size("kit/src", 420, 12)
                .build(cx),
        )
        .child(
            ImageZoom::new("iz", s.picture.clone(), &s.img_zoom, |st: &mut State| {
                &mut st.img_zoom
            })
            .title("Preview")
            .height(140.0)
            .on_close(|st: &mut State| st.img_closed = true)
            .build(cx),
        )
        .child(text("Popup anchor").key("pop-anchor"))
        .child(
            Toggle::new("tgl", "Pin", s.toggle_on)
                .on_change(|st: &mut State, _, on| st.toggle_on = on)
                .build(cx),
        )
        .child(
            ToggleGroup::new("tgrp", "Modes", s.tgroup.iter().cloned())
                .item(ToggleGroupItem::new("a", "A"))
                .item(ToggleGroupItem::new("b", "B"))
                .on_toggle(|st: &mut State, _, id| st.tgroup = vec![id])
                .build(cx),
        )
        .child(
            ButtonGroup::new("bgrp", "Actions")
                .button(cx, "bg1", "One", None, |_, _| {})
                .button(cx, "bg2", "Two", None, |_, _| {})
                .build(cx),
        )
        .child(InputOtp::new("otp", "Code", &s.otp, |st: &mut State| &mut st.otp).build(cx))
        .child(
            TextInput::new("ig", "Host", "weft")
                .prefix("https://")
                .suffix(".dev")
                .trailing(
                    CopyButton::new("cpy", "Copy", "https://weft.dev", s.copied)
                        .on_copy(|st: &mut State, _| st.copied = true)
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            Textarea::new("ta", "Notes", "hello")
                .max_chars(100)
                .build(cx),
        )
        .child(
            Command::new("cmd", &s.cmd, |st: &mut State| &mut st.cmd)
                .group(CommandGroup::new(
                    "Main",
                    [CommandItem::new("run", "Run tests")],
                ))
                .on_select(|st: &mut State, _, id| st.cmd_ran = Some(id))
                .build(cx),
        )
        .child(
            Pagination::new("pg", s.page_num, 10)
                .on_change(|st: &mut State, _, p| st.page_num = p)
                .build(cx),
        )
        .child(
            Carousel::new("car", "Slides", vec![text("S1"), text("S2")], s.slide)
                .on_change(|st: &mut State, _, i| st.slide = i)
                .build(cx),
        )
        .child(AspectRatio::new(80.0, 16.0 / 9.0, text("16:9")).build(cx))
        .child(AvatarGroup::new([("Ada", "AL"), ("Grace", "GH")]).build(cx))
        .child(
            Steps::new(
                "stp",
                [
                    StepItem::new("One", StepState::Done),
                    StepItem::new("Two", StepState::Current),
                ],
            )
            .build(cx),
        )
        .child(
            StatCard::new("FPS", "120")
                .delta("+10%", Tone::Success)
                .sparkline([100.0, 110.0, 120.0], Tone::Success)
                .build(cx),
        )
        .child(
            Rating::new("rat", "Stars", s.stars)
                .on_change(|st: &mut State, _, v| st.stars = v)
                .build(cx),
        );
    if s.alert_open {
        let [d, p] = AlertDialog::new("ad", "Confirm?", "Sure?")
            .on_confirm(|st: &mut State, _| st.alert_open = false)
            .build(cx);
        root = root.child(d).child(p);
    }
    if s.drawer_open {
        let [d, p] = Sheet::new("dr", "Drawer", Edge::Bottom)
            .grab_handle(true)
            .scroll_body(true)
            .on_dismiss(|st: &mut State, _| st.drawer_open = false)
            .build(cx);
        root = root.child(d).child(p);
    }
    if s.popup_open {
        root = root.child(
            PopupList::new(
                "pop",
                "pop-anchor",
                "Commands",
                vec![
                    PopupItem::new("open", "Open file")
                        .description("Jump to workspace file")
                        .icon(Builtin::Folder)
                        .shortcut(["⌘", "P"]),
                    PopupItem::new("save", "Save").disabled(true),
                ],
            )
            .active(Some(0))
            .on_choose(|st: &mut State, _, id| {
                st.popup_picked = Some(id);
                st.popup_open = false;
            })
            .on_dismiss(|st: &mut State| st.popup_open = false)
            .build(cx),
        );
    }
    root
}

#[test]
fn every_design_system_component_mounts_and_interacts_cleanly() {
    let state = State {
        collapsible_open: false,
        accordion_open: vec!["a".into()],
        selected_row: 0,
        counter: 42,
        range: RangeSliderModel::new(15.0, 75.0),
        color: Hsv::from_color(Color::rgba8(59, 130, 246, 255)),
        date: DatePickerModel::new(DateValue::new(2026, 12, 4)),
        time: TimeValue::new(14, 30, 0),
        dt: DateTimeValue::new(DateValue::new(2026, 12, 4), TimeValue::new(14, 30, 0)),
        shortcut: ShortcutRecorderModel::new(Some(ShortcutChord::new(
            Mods {
                cmd: true,
                ..Mods::default()
            },
            "k",
        ))),
        code: "fn main() {\n    println!(\"weft\");\n}".into(),
        order: vec!["One", "Two", "Three"],
        zoom: ZoomPanModel::new(),
        img_zoom: ZoomPanModel::new(),
        img_closed: false,
        split_ratio: 0.5,
        popup_open: true,
        popup_picked: None,
        picture: Picture::from_bytes(Vec::<u8>::new()),
        tip: TooltipModel::new(),
        toggle_on: false,
        tgroup: vec!["a".into()],
        otp: InputOtpModel::new(4),
        cmd: CommandModel::new(),
        cmd_ran: None,
        page_num: 1,
        slide: 0,
        stars: 3,
        copied: false,
        alert_open: true,
        drawer_open: false,
    };
    let mut rt = Runtime::new(state, view, (900.0, 4600.0), 1.0, false);
    let dl = rt.frame();
    assert!(!dl.cmds.is_empty());

    // Toggle collapsible
    assert!(rt.press_key("col1:header"));
    assert!(rt.state().collapsible_open);

    // Toggle accordion item b
    assert!(rt.press_key("acc:b:header"));
    assert!(rt.state().accordion_open.contains(&"b".to_string()));

    // Select list row 2
    assert!(rt.press_key("demo-list:r2"));
    assert_eq!(rt.state().selected_row, 2);

    // A press focuses a time segment; the arrow steps its hour.
    assert!(rt.press_key("tf:hh"));
    rt.key_down(&KeyEvent {
        key: "ArrowUp".into(),
        mods: Mods::default(),
    });
    assert_eq!(rt.state().time.hour, 15);

    // Move sortable item 0 down
    assert!(rt.press_key("demo-sort:One:down"));
    assert_eq!(rt.state().order, vec!["Two", "One", "Three"]);

    // Zoom in and reset
    assert!(rt.press_key("zp:in"));
    assert!(rt.state().zoom.zoom > 1.0);
    assert!(rt.press_key("zp:reset"));
    assert_eq!(rt.state().zoom.zoom, 1.0);

    // Arm shortcut recorder and record Cmd+P
    assert!(rt.press_key("sr"));
    assert!(rt.state().shortcut.is_recording());
    rt.focus("sr");
    rt.key_down(&KeyEvent {
        key: "p".into(),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    assert_eq!(rt.state().shortcut.chord().unwrap().key, "p");

    // Open date picker popover & select a day
    assert!(rt.press_key("dp:trigger"));
    assert!(rt.state().date.is_open());
    let _ = rt.frame();
    assert!(rt.press_key("dp:cal:2026-12-10"));
    assert_eq!(rt.state().date.value(), DateValue::new(2026, 12, 10));
    assert!(!rt.state().date.is_open());

    // Step ratio Split divider via keyboard
    rt.focus("sp:divider");
    rt.key_down(&KeyEvent {
        key: "ArrowRight".into(),
        mods: Mods::default(),
    });
    assert!(rt.state().split_ratio > 0.5);

    // Choose item in PopupList overlay
    assert!(rt.press_key("pop:open"));
    assert_eq!(rt.state().popup_picked.as_deref(), Some("open"));
    assert!(!rt.state().popup_open);

    // Close ImageZoom preview
    assert!(rt.press_key("iz:close"));
    assert!(rt.state().img_closed);

    // Exercise headless primitives directly
    let rf = RovingFocus::new(RovingAxis::Horizontal);
    assert_eq!(
        rf.step("ArrowRight", 0, 3, |_| true),
        RovingOutcome::Moved(1)
    );
    let mut nav = ListNav::new();
    assert!(nav.handle_key("ArrowDown", 3, |i| i != 1));
    assert_eq!(nav.active(), Some(0));
    assert!(nav.handle_key("ArrowDown", 3, |i| i != 1));
    assert_eq!(nav.active(), Some(2));
    let mut disc = DisclosureState::new(false);
    assert!(disc.toggle());
    assert!(disc.is_open());
    disc.close();
    assert!(!disc.is_open());

    // Confirm AlertDialog & test block components
    assert!(rt.press_key("ad:confirm"));
    assert!(!rt.state().alert_open);
    assert!(rt.press_key("tgl"));
    assert!(rt.state().toggle_on);
    assert!(rt.press_key("tgrp:b"));
    assert_eq!(rt.state().tgroup, vec!["b"]);
    assert!(rt.press_key("cpy"));
    assert!(rt.state().copied);
    assert!(rt.press_key("cmd:item:run"));
    assert_eq!(rt.state().cmd_ran.as_deref(), Some("run"));
    assert!(rt.press_key("pg:next"));
    assert_eq!(rt.state().page_num, 2);
    assert!(rt.press_key("car:next"));
    assert_eq!(rt.state().slide, 1);
    assert!(rt.press_key("rat:s5"));
    assert_eq!(rt.state().stars, 5);
}

#[test]
fn penta_presets_and_settings_components_work() {
    #[derive(Default)]
    struct Prefs {
        accent: String,
        dismissed: bool,
    }
    fn view(s: &Prefs, cx: &Cx) -> El<Prefs> {
        col()
            .gap(8.0)
            .child(
                SettingsCard::new()
                    .key("sc")
                    .title("Appearance")
                    .row(
                        SettingsRow::new(
                            "Accent",
                            SwatchPicker::new(
                                "sw",
                                "Accent",
                                [
                                    Swatch::new("cyan", "Cyan", Color::hex(0x1BA6E0)),
                                    Swatch::new("rose", "Rose", Color::hex(0xF06285)),
                                ],
                                Some(s.accent.as_str()),
                            )
                            .on_select(|st: &mut Prefs, _, id| st.accent = id)
                            .build(cx),
                        )
                        .hint("Focus rings and active pills."),
                    )
                    .build(cx),
            )
            .child(
                Banner::callout("co", Tone::Success, "Workspace preferences updated.")
                    .title("Saved")
                    .dismiss("Dismiss", |st: &mut Prefs, _| st.dismissed = true)
                    .build(cx),
            )
    }

    let mut rt = Runtime::new(
        Prefs {
            accent: "cyan".into(),
            dismissed: false,
        },
        view,
        (600.0, 400.0),
        1.0,
        false,
    );
    rt.set_theme(
        Theme::penta_dark()
            .with_corners(CornerStyle::Soft)
            .with_density(Density::Compact),
    );
    rt.frame();

    assert!(rt.press_key("sw:rose"));
    assert_eq!(rt.state().accent, "rose");
    assert!(rt.press_key("co:dismiss"));
    assert!(rt.state().dismissed);

    // Verify Penta & Classic presets and concentric CornerStyle / Density builders
    let pl = Theme::penta_light().with_corners(CornerStyle::Sharp);
    assert_eq!(pl.radii.small, 2.0);
    assert_eq!(pl.radii.large, 4.0);
    let cl = Theme::classic_light().with_density(Density::Comfortable);
    assert_eq!(cl.spacing.s4, 20.0);
    assert!(Theme::penta_dark().scheme.is_dark());
    assert!(Theme::classic_dark().scheme.is_dark());
}

#[test]
fn framed_controls_have_symmetric_insets_and_aligned_rails() {
    use weft::{Rect, row};
    use weft_kit::{SearchBar, StatusBar, StatusBarItem, Switch, SwitchSize};

    struct S {
        q: String,
        shortcut: ShortcutRecorderModel,
    }
    fn view(s: &S, cx: &Cx) -> El<S> {
        col()
            .w(420.0)
            .gap(12.0)
            .child(
                row()
                    .align(weft::Align::Start)
                    .gap(12.0)
                    .child(
                        Switch::new("sw-sm", "Small")
                            .size(SwitchSize::Small)
                            .hide_label()
                            .build(cx),
                    )
                    .child(
                        Switch::new("sw-md", "Medium")
                            .size(SwitchSize::Medium)
                            .hide_label()
                            .build(cx),
                    )
                    .child(
                        Switch::new("sw-lg", "Large")
                            .size(SwitchSize::Large)
                            .hide_label()
                            .build(cx),
                    ),
            )
            .child(
                StatusBar::new()
                    .key("sb")
                    .leading(
                        StatusBarItem::new("main")
                            .key("sb-branch")
                            .icon(Builtin::Zap)
                            .on_press(|_, _| {}),
                    )
                    .build(cx),
            )
            .child(
                TextInput::new("ti-clear", "User", "weft")
                    .clearable(true)
                    .on_change(|_, _, _| {})
                    .build(cx),
            )
            .child(
                TextInput::new("ti-pass", "Pass", "secret")
                    .password(true)
                    .on_toggle_reveal(|_, _| {})
                    .build(cx),
            )
            .child(
                TextInput::new("ti-copy", "Token", "wft_live_123")
                    .read_only(true)
                    .copyable(true)
                    .build(cx),
            )
            .child(
                TextInput::new("ti-err", "URL", "http://bad")
                    .invalid(true)
                    .trailing_icon(Builtin::CircleAlert)
                    .build(cx),
            )
            .child(
                SearchBar::new("srch", "Find", &s.q)
                    .on_change(|_, _, _| {})
                    .on_next(|_, _| {})
                    .build(cx),
            )
            .child(
                ShortcutRecorder::new("sr-rail", "Shortcut", &s.shortcut, |st: &mut S| {
                    &mut st.shortcut
                })
                .build(cx),
            )
    }

    let mut rt = Runtime::new(
        S {
            q: "weft".into(),
            shortcut: ShortcutRecorderModel::new(Some(ShortcutChord::new(
                Mods {
                    cmd: true,
                    ..Mods::default()
                },
                "k",
            ))),
        },
        view,
        (600.0, 540.0),
        1.0,
        false,
    );
    rt.frame();

    let assert_sym_left = |name: &str, outer: Rect, inner: Rect, border: f32| {
        let top = inner.y - (outer.y + border);
        let bot = (outer.y + outer.h - border) - (inner.y + inner.h);
        let left = inner.x - (outer.x + border);
        assert!(
            (top - bot).abs() <= 0.5 && (top - left).abs() <= 0.5,
            "{name}: asymmetric left/top/bottom insets top={top:.2} bot={bot:.2} left={left:.2}"
        );
    };
    let assert_sym_right = |name: &str, outer: Rect, inner: Rect, border: f32| {
        let top = inner.y - (outer.y + border);
        let bot = (outer.y + outer.h - border) - (inner.y + inner.h);
        let right = (outer.x + outer.w - border) - (inner.x + inner.w);
        assert!(
            (top - bot).abs() <= 0.5 && (top - right).abs() <= 0.5,
            "{name}: asymmetric right/top/bottom insets top={top:.2} bot={bot:.2} right={right:.2}"
        );
    };

    // 1. Switch knob symmetric inset on all 3 sizes
    for (sw_key, knob_key, track_w) in [
        ("sw-sm", "sw-sm:knob", 28.0_f32),
        ("sw-md", "sw-md:knob", 36.0_f32),
        ("sw-lg", "sw-lg:knob", 44.0_f32),
    ] {
        let outer_row = rt.rect_of(sw_key).expect("switch row");
        let track = Rect::new(outer_row.x, outer_row.y, track_w, outer_row.h);
        let knob = rt.rect_of(knob_key).expect("switch knob");
        assert_sym_left(sw_key, track, knob, 1.0);
    }

    // 2. StatusBar pill symmetric inset (2 px top/bottom/left)
    let sb = rt.rect_of("sb").expect("status bar");
    let sb_btn = rt.rect_of("sb-branch").expect("status bar item");
    assert_sym_left("StatusBar", sb, sb_btn, 1.0);

    // 3. Stacked TextInput trailing action buttons: symmetric 3 px inset + identical right X rail
    let r_clear = rt.rect_of("ti-clear:clear").expect("clear");
    let r_reveal = rt.rect_of("ti-pass:reveal").expect("reveal");
    let r_copy = rt.rect_of("ti-copy:copy").expect("copy");
    assert_sym_right(
        "TextInput clear",
        rt.rect_of("ti-clear").unwrap(),
        r_clear,
        1.0,
    );
    assert_sym_right(
        "TextInput reveal",
        rt.rect_of("ti-pass").unwrap(),
        r_reveal,
        1.0,
    );
    assert_sym_right(
        "TextInput copy",
        rt.rect_of("ti-copy").unwrap(),
        r_copy,
        1.0,
    );
    assert!(
        (r_clear.x - r_reveal.x).abs() <= 0.5 && (r_reveal.x - r_copy.x).abs() <= 0.5,
        "TextInput trailing buttons misaligned: clear.x={} reveal.x={} copy.x={}",
        r_clear.x,
        r_reveal.x,
        r_copy.x
    );

    // 4. SearchBar trailing button symmetric inset (3 px top/bottom/right)
    let srch = rt.rect_of("srch").expect("search bar");
    let srch_next = rt.rect_of("srch:next").expect("search next");
    assert_sym_right("SearchBar next", srch, srch_next, 1.0);

    // 5. ShortcutRecorder trailing clear button matches Medium TextInput 28x28 + 3 px rail
    let sr_box = rt.rect_of("sr-rail:box").expect("shortcut recorder box");
    let sr_clear = rt
        .rect_of("sr-rail:clear")
        .expect("shortcut recorder clear");
    assert_sym_right("ShortcutRecorder clear", sr_box, sr_clear, 1.0);
    assert!(
        (sr_clear.w - 28.0).abs() <= 0.5 && (sr_clear.h - 28.0).abs() <= 0.5,
        "ShortcutRecorder clear button must be 28x28, got {}x{}",
        sr_clear.w,
        sr_clear.h
    );
    assert!(
        (sr_clear.x - r_clear.x).abs() <= 0.5,
        "ShortcutRecorder clear button misaligned with TextInput rail: sr={} text_input={}",
        sr_clear.x,
        r_clear.x
    );
}

fn collect_rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// `src` without comments and without the items marked `#[cfg(test)]`. Removed text keeps its
/// newlines, so line numbers still match the file.
fn strip_comments_and_tests(src: &str) -> String {
    let code = strip_comments(src);
    let mut out = String::with_capacity(code.len());
    let mut rest = code.as_str();
    while let Some(at) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..at]);
        let end = at + item_len(&rest[at..]);
        out.extend(rest[at..end].chars().filter(|&c| c == '\n'));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The byte length of the item `code` starts with, its attributes included: up to the `;` that
/// ends it, or the `}` that closes its body.
fn item_len(code: &str) -> usize {
    let bytes = code.as_bytes();
    let (mut braces, mut others) = (0usize, 0usize);
    let mut i = 0;
    while i < bytes.len() {
        if let Some(lit) = literal_at(code, i) {
            i = lit.end;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' => others += 1,
            b')' | b']' => others -= 1,
            b'{' => braces += 1,
            b'}' => {
                braces -= 1;
                if braces == 0 && others == 0 {
                    return i + 1;
                }
            }
            b';' if braces == 0 && others == 0 => return i + 1,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

/// A string or char literal in source code: the byte range of what is between its quotes, the
/// byte after it, and whether it is a string.
struct Lit {
    body: std::ops::Range<usize>,
    end: usize,
    is_str: bool,
}

/// The string literal (plain, raw or byte) or char literal that starts at byte `i` of `code`.
fn literal_at(code: &str, i: usize) -> Option<Lit> {
    let bytes = code.as_bytes();
    let ident_before = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
    match bytes[i] {
        b'\'' => {
            let rest = &code[i + 1..];
            let len = match rest.strip_prefix('\\') {
                Some(esc) if esc.starts_with('u') => 1 + esc.find('\'')?,
                Some(esc) => 1 + esc.chars().next()?.len_utf8(),
                None => rest
                    .chars()
                    .next()
                    .filter(|&c| c != '\'' && c != '\n')?
                    .len_utf8(),
            };
            rest[len..].starts_with('\'').then(|| Lit {
                body: i + 1..i + 1 + len,
                end: i + 2 + len,
                is_str: false,
            })
        }
        b'"' => {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'"' {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            let j = j.min(bytes.len());
            Some(Lit {
                body: i + 1..j,
                end: (j + 1).min(bytes.len()),
                is_str: true,
            })
        }
        b'r' | b'b' if !ident_before => {
            let mut start = i + 1;
            if bytes[i] == b'b' {
                match bytes.get(start) {
                    Some(b'r') => start += 1,
                    Some(b'"') => return literal_at(code, start),
                    _ => return None,
                }
            }
            let hashes = bytes[start..].iter().take_while(|&&c| c == b'#').count();
            if bytes.get(start + hashes) != Some(&b'"') {
                return None;
            }
            let body_start = start + hashes + 1;
            let close = format!("\"{}", "#".repeat(hashes));
            let len = code[body_start..]
                .find(&close)
                .unwrap_or(code.len() - body_start);
            Some(Lit {
                body: body_start..body_start + len,
                end: (body_start + len + close.len()).min(code.len()),
                is_str: true,
            })
        }
        _ => None,
    }
}

fn strip_comments(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut chars = code.char_indices().peekable();
    let mut block_depth = 0usize;

    while let Some((i, ch)) = chars.next() {
        if block_depth > 0 {
            if ch == '/' && chars.peek().is_some_and(|&(_, c)| c == '*') {
                chars.next();
                block_depth += 1;
            } else if ch == '*' && chars.peek().is_some_and(|&(_, c)| c == '/') {
                chars.next();
                block_depth -= 1;
            } else if ch == '\n' {
                out.push('\n');
            }
            continue;
        }

        // Raw string literal: r"...", r#"..."#, br#"..."#, cr#"..."#
        let raw_prefix = (ch == 'r' && chars.peek().is_some_and(|&(_, c)| c == '"' || c == '#'))
            || ((ch == 'b' || ch == 'c')
                && code[i + ch.len_utf8()..].starts_with('r')
                && code[i + ch.len_utf8() + 1..]
                    .chars()
                    .next()
                    .is_some_and(|c| c == '"' || c == '#'));
        if raw_prefix {
            let prev_ok = i == 0
                || !code[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|p| p.is_alphanumeric() || p == '_');
            if prev_ok {
                let mut rest = &code[i..];
                let mut advance_bytes = 0usize;
                if ch == 'b' || ch == 'c' {
                    advance_bytes += ch.len_utf8();
                    rest = &rest[ch.len_utf8()..];
                }
                advance_bytes += 1;
                rest = &rest[1..];
                let hashes = rest.bytes().take_while(|&b| b == b'#').count();
                advance_bytes += hashes;
                rest = &rest[hashes..];
                if rest.starts_with('"') {
                    advance_bytes += 1;
                    rest = &rest[1..];
                    let close = format!("\"{}", "#".repeat(hashes));
                    let body_len = rest
                        .find(&close)
                        .map(|p| p + close.len())
                        .unwrap_or(rest.len());
                    let end = i + advance_bytes + body_len;
                    out.push_str(&code[i..end]);
                    while chars.peek().is_some_and(|&(idx, _)| idx < end) {
                        chars.next();
                    }
                    continue;
                }
            }
        }

        // Standard string literal: "..."
        if ch == '"' {
            out.push('"');
            while let Some((_, sc)) = chars.next() {
                out.push(sc);
                if sc == '\\' {
                    if let Some((_, esc)) = chars.next() {
                        out.push(esc);
                    }
                } else if sc == '"' {
                    break;
                }
            }
            continue;
        }

        // Char / byte literal: 'x', '\n', '\u{...}' (do not match lifetimes like 'a / 'static)
        if ch == '\'' {
            let after = &code[i + 1..];
            if let Some(rest_after_escape) = after.strip_prefix('\\') {
                if let Some(close_rel) = rest_after_escape.find('\'')
                    && !rest_after_escape[..close_rel].contains('\n')
                {
                    let end = i + 2 + close_rel + 1;
                    out.push_str(&code[i..end]);
                    while chars.peek().is_some_and(|&(idx, _)| idx < end) {
                        chars.next();
                    }
                    continue;
                }
            } else if let Some(first) = after.chars().next()
                && first != '\''
                && first != '\n'
                && after[first.len_utf8()..].starts_with('\'')
            {
                let end = i + 1 + first.len_utf8() + 1;
                out.push_str(&code[i..end]);
                while chars.peek().is_some_and(|&(idx, _)| idx < end) {
                    chars.next();
                }
                continue;
            }
        }

        // Line comment: //...
        if ch == '/' && chars.peek().is_some_and(|&(_, c)| c == '/') {
            for (_, lc) in chars.by_ref() {
                if lc == '\n' {
                    out.push('\n');
                    break;
                }
            }
            continue;
        }

        // Block comment: /* ... */
        if ch == '/' && chars.peek().is_some_and(|&(_, c)| c == '*') {
            chars.next();
            block_depth = 1;
            continue;
        }

        out.push(ch);
    }
    out
}

fn slice_window(s: &str, start: usize, max_bytes: usize) -> &str {
    let mut end = start.saturating_add(max_bytes).min(s.len());
    while end < s.len() && !s.is_char_boundary(end) {
        end += 1;
    }
    &s[start..end]
}

/// The lines of `code` where a raw danger fill has white ink after it in the same statement,
/// however the colour's path is written (`Color::WHITE`, `weft::Color::WHITE`).
fn white_on_danger_lines(code: &str) -> Vec<usize> {
    let white_ink = |chain: &str| {
        chain.match_indices(".color(").any(|(i, call)| {
            let arg = chain[i + call.len()..].split(')').next().unwrap_or("");
            arg.trim().ends_with("Color::WHITE")
        })
    };
    let mut out = Vec::new();
    for fill in [
        ".fill(c.danger)",
        ".fill(colors.danger)",
        ".fill(t.colors.danger)",
    ] {
        let mut from = 0;
        while let Some(pos) = code[from..].find(fill) {
            let start = from + pos;
            let window = slice_window(code, start, 1200);
            let statement = window.split(';').next().unwrap_or(window);
            if white_ink(statement) {
                out.push(code[..start].lines().count());
            }
            from = start + fill.len();
        }
    }
    out
}

#[test]
fn the_white_on_danger_check_reads_a_qualified_white_far_from_the_fill() {
    let pill = format!(
        "row()\n    .fill(c.danger)\n{}    .child(text(x).color(weft::Color::WHITE));\n",
        "    .center()\n".repeat(40)
    );
    assert_eq!(white_on_danger_lines(&pill), [2]);
    let safe = "row().fill(c.danger);\ntext(x).color(Color::WHITE);\n";
    assert!(
        white_on_danger_lines(safe).is_empty(),
        "another statement's ink is not the fill's"
    );
    let fixed = "row().fill(solid_danger_fill(t)).child(text(x).color(Color::WHITE));";
    assert!(white_on_danger_lines(fixed).is_empty());
}

#[test]
fn strip_comments_and_slice_window_preserve_utf8_and_string_literals() {
    let src = r##"
let label = "https://weft.dev · 120×60 — © 2026 ° … →"; // trailing comment
let raw = r#"https://raw.dev // /* not a comment */"#;
let quote_char = '"'; /* nested /* comment */ still comment */ let after = text("ok").color(c.text_faint);
#[cfg(test)]
mod tests { let ignored = text("no}").color(c.text_faint); fn f() { '}'; } }
#[cfg(test)]
#[derive(Debug)]
struct OnlyInTests([u8; 2]);
fn kept_after_tests() { text("still scanned"); }
"##;
    let stripped = strip_comments_and_tests(src);
    assert!(stripped.contains("https://weft.dev · 120×60 — © 2026 ° … →"));
    assert!(!stripped.contains("trailing comment"));
    assert!(stripped.contains("https://raw.dev // /* not a comment */"));
    assert!(!stripped.contains("still comment"));
    assert!(stripped.contains("let after = text(\"ok\").color(c.text_faint);"));
    assert!(!stripped.contains("ignored"));
    assert!(!stripped.contains("OnlyInTests"));
    assert!(stripped.contains("text(\"still scanned\")"));
    assert_eq!(stripped.lines().count(), src.lines().count());

    // Slicing mid-codepoint across multi-byte UTF-8 must never panic.
    let utf8 = "text(\"×·—…→°©\")";
    for max_bytes in 0..=utf8.len() + 2 {
        let w = slice_window(utf8, 0, max_bytes);
        assert!(w.is_char_boundary(w.len()));
    }
}

fn extract_balanced_call_arg(s: &str, open_paren: usize) -> Option<&str> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    for (idx, &b) in bytes[open_paren..].iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[open_paren + 1..open_paren + idx]);
                }
            }
            _ => {}
        }
    }
    None
}

fn strip_helper_calls(expr: &str, helpers: &[&str]) -> String {
    let mut current = expr.to_string();
    loop {
        let mut changed = false;
        for &helper in helpers {
            let needle = format!("{helper}(");
            if let Some(pos) = current.find(&needle) {
                let open = pos + helper.len();
                if let Some(arg) = extract_balanced_call_arg(&current, open) {
                    let end = open + arg.len() + 2;
                    current.replace_range(pos..end, " ");
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }
    current
}

/// The expression that starts at `start`: up to the `;` that ends its statement, or the bracket
/// that closes the call it is an argument of. Brackets inside string literals do not count.
fn expression_from(s: &str, start: usize) -> &str {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in s[start..].char_indices() {
        if in_str {
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return &s[start..start + i];
                }
            }
            ';' if depth == 0 => return &s[start..start + i],
            _ => {}
        }
    }
    &s[start..]
}

/// The rest of the block `start` is in, up to the bracket that closes it.
fn block_from(s: &str, start: usize) -> &str {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in s[start..].char_indices() {
        if in_str {
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return &s[start..start + i];
                }
            }
            _ => {}
        }
    }
    &s[start..]
}

/// The identifier `s` ends with, if any.
fn trailing_ident(s: &str) -> Option<&str> {
    let s = s.trim_end();
    let from = s
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(0, |i| i + 1);
    (from < s.len()).then(|| &s[from..])
}

/// What the statement that holds `pos` starts its chain from: `cell` in
/// `let mut cell = cell.key(..).role(..)`.
fn chain_receiver(code: &str, from: usize, pos: usize) -> Option<&str> {
    let start = code[from..pos].rfind(';').map_or(from, |i| from + i + 1);
    let mut stmt = code[start..pos].trim_start();
    if let Some(rest) = stmt.strip_prefix("let ") {
        stmt = rest.trim_start_matches("mut ");
    }
    if let Some(eq) = stmt.find(" = ")
        && stmt[..eq].chars().all(|c| c.is_alphanumeric() || c == '_')
    {
        stmt = stmt[eq + 3..].trim_start();
    }
    let end = stmt
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(stmt.len());
    (end > 0).then(|| &stmt[..end])
}

/// Rows of a list that are pressed and never zoom (`Pressing::press` is for what is pressed on
/// its own), named by the key their builder gives them.
const LIST_ROWS: &[&str] = &[
    // A CategoryBar row, which highlights its slice.
    r#".key(format!("{}:cat:{i}", self.key))"#,
    // A Calendar agenda row: an event of the day.
    r#".key(format!("{k}:event:{}:{}", e.id, day.to_iso()))"#,
    // A NavigationRail destination, a link of a nav: it highlights and its mark slides.
    r#".key(format!("{}:r:{}", self.key, it.id))"#,
];

/// Whether the `Role::Button` at `pos` makes a hand-built button that has no press on its own
/// chain. The role counts when it is given to a `row()`, `col()` or `el()` whose expression it
/// is in; the press (`.press(` or `.press_in_place(`) may sit on that chain, or on a later
/// `name = name…` of the `let` it is bound to. These never zoom, so need none:
/// - an `OptionRow` given the role, which is a row;
/// - a header that opens a section (`.expanded(..)`);
/// - an item the pointer drags (`.on_drag..`), which moves with the pointer instead;
/// - a cell a track hands to the closure of `build_with(cx, |i, cell| ..)` when the role goes on
///   that `cell` parameter: the track gives it the press;
/// - a button drawn at a `Press` scale by a state the app keeps (`.scale(..Press::..)`, the
///   HoldToConfirm), whose press follows that state;
/// - a row of a list (`LIST_ROWS`), which only highlights.
fn button_lacks_press(code: &str, pos: usize) -> bool {
    let back = &code[..pos];
    if let Some(bw) = back.rfind("build_with(") {
        let args_at = bw + "build_with(".len();
        let args = expression_from(code, args_at);
        let cell = args.split('|').nth(1).and_then(|params| {
            let last = params.rsplit(',').next()?.trim();
            let last = last.split(':').next()?.trim();
            Some(last.trim_start_matches("mut ").trim())
        });
        let body_at = args.find('{').map_or(args_at, |i| args_at + i + 1);
        if args_at + args.len() > pos
            && cell.is_some_and(|cell| chain_receiver(code, body_at, pos) == Some(cell))
        {
            return false;
        }
    }
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut frames: Vec<usize> = ["row()", "col()", "el()"]
        .iter()
        .flat_map(|p| back.match_indices(p).map(|(i, _)| i))
        .filter(|&f| !back[..f].ends_with(is_ident))
        .collect();
    frames.sort_unstable_by(|a, b| b.cmp(a));
    let Some(frame) = frames
        .into_iter()
        .find(|&f| f + expression_from(code, f).len() > pos)
    else {
        return false;
    };
    if back[frame..].contains("OptionRow::new(") {
        return false;
    }
    let chain = expression_from(code, frame);
    let after_role = pos + "Role::Button)".len();
    if chain.contains(".expanded(") || expression_from(code, after_role).contains(".expanded(") {
        return false;
    }
    let pressed = |chain: &str| chain.contains(".press(") || chain.contains(".press_in_place(");
    if pressed(chain) || chain.contains(".on_drag") {
        return false;
    }
    // A held state drawn as a press: the `Press::` is the `.scale(` argument itself.
    let held_press = chain
        .match_indices(".scale(")
        .any(|(i, m)| expression_from(chain, i + m.len()).contains("Press::"));
    if held_press {
        return false;
    }
    if LIST_ROWS.iter().any(|key| chain.contains(key)) {
        return false;
    }
    let bound = code[..frame].trim_end();
    let Some(name) = bound.strip_suffix('=').and_then(trailing_ident) else {
        return true;
    };
    let rest_at = frame + chain.len();
    let rest = block_from(code, rest_at);
    let again = format!("{name} = {name}");
    !rest
        .match_indices(&again)
        .any(|(i, _)| pressed(expression_from(rest, i)))
}

#[test]
fn common_ui_bug_source_invariants() {
    use std::fs;
    use std::path::Path;

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest.join("src");
    let gallery_dir = manifest.join("gallery");

    let mut files = Vec::new();
    collect_rs_files(&src_dir, &mut files);
    collect_rs_files(&gallery_dir, &mut files);

    let mut raw_hover_hits = Vec::new();
    let mut dim_selected_hover_hits = Vec::new();
    let mut missing_scale = Vec::new();
    let mut raw_scale_literals = Vec::new();
    let mut shadow_hits = Vec::new();
    let mut white_on_raw_danger = Vec::new();
    let mut translucent_muted_text = Vec::new();
    let mut raw_semantic_text = Vec::new();
    let mut faint_info_text = Vec::new();
    let mut overlay_transition_missing = Vec::new();
    let mut hand_built_menu_panels = Vec::new();

    for path in files {
        let rel = path
            .strip_prefix(manifest)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let is_src = rel.starts_with("src/");
        let raw_text = fs::read_to_string(&path).expect("read source");
        let code = strip_comments_and_tests(&raw_text);

        // 1. Zero drop shadows anywhere in kit/src or kit/gallery (Rule 5)
        for (idx, line) in code.lines().enumerate() {
            if line.contains(".shadow(") {
                shadow_hits.push(format!("{rel}:{}", idx + 1));
            }
            if rel != "src/look.rs" && line.contains(".pressed_scale(") {
                raw_scale_literals.push(format!("{rel}:{}", idx + 1));
            }
        }

        // 2. No raw surface hover fills even inside conditionals (Rule 3)
        let mut scan = code.as_str();
        let mut offset = 0usize;
        while let Some(pos) = scan.find(".hover_fill(") {
            let call_start = offset + pos;
            let open = call_start + ".hover_fill".len();
            if let Some(arg) = extract_balanced_call_arg(&code, open) {
                let stripped = strip_helper_calls(
                    arg,
                    &[
                        "hover_surface",
                        "held_surface",
                        "hover_selected",
                        "selected_fill",
                        "hover_veil",
                        "hover",
                        "held",
                    ],
                );
                for forbidden in [
                    "c.overlay",
                    "t.colors.overlay",
                    "c.sunken",
                    "t.colors.sunken",
                    "c.raised",
                    "t.colors.raised",
                    "c.page",
                    "t.colors.page",
                ] {
                    if stripped.contains(forbidden) {
                        let line_no = code[..call_start].lines().count();
                        raw_hover_hits.push(format!("{rel}:{line_no} ({forbidden})"));
                        break;
                    }
                }
            }
            offset = call_start + ".hover_fill(".len();
            scan = &code[offset..];
        }

        // 3. No selected_fill(t) paired with unconditional .hover_fill(hover(t)) dimming (Rule 3)
        let mut sel_scan = code.as_str();
        let mut sel_off = 0usize;
        while let Some(pos) = sel_scan.find("selected_fill(") {
            let start = sel_off + pos;
            let window = slice_window(&code, start, 260);
            if window.contains(".hover_fill(hover(t))") && !window.contains("hover_selected") {
                let line_no = code[..start].lines().count();
                dim_selected_hover_hits.push(format!("{rel}:{line_no}"));
            }
            sel_off = start + "selected_fill(".len();
            sel_scan = &code[sel_off..];
        }

        // 4. No Color::WHITE ink on a raw danger fill (WCAG 2.1 AA)
        for line_no in white_on_danger_lines(&code) {
            white_on_raw_danger.push(format!("{rel}:{line_no}"));
        }

        // 5. Inspect text(...) builder chains for WCAG AA violations
        let mut t_scan = code.as_str();
        let mut t_off = 0usize;
        while let Some(pos) = t_scan.find("text(") {
            let start = t_off + pos;
            let prev = if start > 0 {
                code.as_bytes()[start - 1]
            } else {
                b' '
            };
            if !prev.is_ascii_alphanumeric() && prev != b'_' {
                let slice = slice_window(&code, start, 260);
                // Bound to this text(...) chain up to its next child/closing paren statement
                let chain_end = slice
                    .find(".child(")
                    .or_else(|| slice.find(");"))
                    .unwrap_or(slice.len());
                let chain = &slice[..chain_end];
                let line_no = code[..start].lines().count();
                if chain.contains(".color(c.text_muted.with_alpha(")
                    || chain.contains(".color(t.colors.text_muted.with_alpha(")
                {
                    translucent_muted_text.push(format!("{rel}:{line_no}"));
                }
                if chain.contains(".color(c.warning)")
                    || chain.contains(".color(c.success)")
                    || chain.contains(".color(t.colors.warning)")
                    || chain.contains(".color(t.colors.success)")
                {
                    raw_semantic_text.push(format!("{rel}:{line_no}"));
                }
                if chain.contains(".color(c.text_faint)")
                    || chain.contains(".color(t.colors.text_faint)")
                {
                    faint_info_text.push(format!("{rel}:{line_no}"));
                }
            }
            t_off = start + "text(".len();
            t_scan = &code[t_off..];
        }

        if is_src {
            // A hand-built button (a `row()`, `col()` or `el()` given the role) needs the press
            // on its own chain (see `button_lacks_press`).
            for (pos, _) in code.match_indices("Role::Button") {
                if button_lacks_press(&code, pos) {
                    let line_no = code[..pos].lines().count();
                    missing_scale.push(format!("{rel}:{line_no}"));
                }
            }

            // 6. An anchored overlay fades in and out as a whole: the `overlay()` itself
            //    carries the popover transitions, as `overlay_surface(t, overlay())` or with
            //    `.exit(popover_exit(..))` on its own chain. Only a keyed element with its own
            //    exit stays while it leaves, so a surface (and its exit) on a panel inside the
            //    overlay is dropped at once with the overlay when the popup closes.
            let mut o_off = 0usize;
            while let Some(pos) = code[o_off..].find("overlay()") {
                let start = o_off + pos;
                o_off = start + "overlay()".len();
                if code[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|ch| ch.is_alphanumeric() || ch == '_')
                {
                    continue;
                }
                let chain = expression_from(&code, start);
                let anchored = [".anchor(", ".anchor_caret(", ".anchor_rect("]
                    .iter()
                    .any(|a| chain.contains(a));
                // A submenu opens and closes with the row it hangs from, without transitions.
                if !anchored || chain.contains(".submenu_of(") {
                    continue;
                }
                let before: String = code[..start]
                    .chars()
                    .rev()
                    .filter(|ch| !ch.is_whitespace())
                    .take(20)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                let surfaced = [
                    "overlay_surface(t,",
                    "overlay_surface(&t,",
                    "menu_surface(t,",
                    "menu_surface(&t,",
                ]
                .iter()
                .any(|s| before.ends_with(s));
                if !surfaced && !chain.contains(".exit(popover_exit(") {
                    let line_no = code[..start].lines().count();
                    overlay_transition_missing.push(format!("{rel}:{line_no}"));
                }
            }

            // 7. A popup that lists OptionRows, or opens a menu or a menu-like panel, is a menu:
            //    the overlay is `menu_surface` (the popover surface and its transitions, one
            //    inset, the minimum width) and its section labels are `OptionHeading`, so every
            //    menu shares one anatomy. A modal (a scrim) is a dialog.
            let menu_like = [
                "OptionRow::new(",
                "dropdown_menu(",
                "menu_inset(",
                "MENU_MIN_W",
            ]
            .iter()
            .any(|p| code.contains(p));
            if is_src
                && !rel.ends_with("option_row.rs")
                && menu_like
                && code.contains("overlay()")
                && !code.contains("scrim_for(")
            {
                // Dropdown opens a menu, or a content panel (`Dropdown::panel`, a dialog with a
                // popover's padding) that is built on the popover surface, as Popover's is.
                let dialog_panel = rel == "src/dropdown.rs" && code.contains("Role::Dialog");
                let hand_built = ["overlay_surface(", "overlay_border(", "Role::Heading"]
                    .iter()
                    .filter(|p| !(dialog_panel && **p == "overlay_surface("))
                    .find(|p| code.contains(**p));
                if !code.contains("menu_surface(") || hand_built.is_some() {
                    hand_built_menu_panels.push(format!(
                        "{rel} ({})",
                        hand_built.unwrap_or(&"no menu_surface")
                    ));
                }
            }
            // The surface goes on the overlay, never on a panel inside it.
            let mut s_off = 0usize;
            while let Some(pos) = ["overlay_surface(", "menu_surface("]
                .iter()
                .filter_map(|f| code[s_off..].find(f).map(|p| p + f.len() - 1))
                .min()
            {
                let open = s_off + pos;
                s_off = open + 1;

                let Some(args) = extract_balanced_call_arg(&code, open) else {
                    continue;
                };
                let target = args
                    .split_once(',')
                    .map_or("", |(_, rest)| rest.trim_start());
                // `el` is the overlay a surface helper is handed by its caller.
                if !target.starts_with("overlay()") && target != "el" {
                    let line_no = code[..open].lines().count();
                    overlay_transition_missing.push(format!("{rel}:{line_no} (surface)"));
                }
            }
            let has_floating_menu = code.contains("weft::context_menu(")
                || code.contains("weft::menu(")
                || code.contains("menu(cx,");
            // `dropdown_menu` (context_menu.rs) carries the popover transitions itself.
            if has_floating_menu
                && !code.contains("dropdown_menu(")
                && !(code.contains("popover_enter(") && code.contains("popover_exit("))
            {
                overlay_transition_missing.push(rel.clone());
            }
        }
    }

    assert!(
        shadow_hits.is_empty(),
        "Drop shadows are forbidden in weft-kit (Rule 5): {shadow_hits:?}"
    );
    assert!(
        raw_hover_hits.is_empty(),
        "Raw surface hover fills found (use hover(t) or hover_surface(t, base)): {raw_hover_hits:?}"
    );
    assert!(
        dim_selected_hover_hits.is_empty(),
        "Selected rows dimming on hover (pair selected_fill with hover_selected): {dim_selected_hover_hits:?}"
    );
    assert!(
        missing_scale.is_empty(),
        "Role::Button modules missing the press (Pressing::press): {missing_scale:?}"
    );
    assert!(
        raw_scale_literals.is_empty(),
        "Raw pressed_scale found (use Pressing::press): {raw_scale_literals:?}"
    );
    assert!(
        white_on_raw_danger.is_empty(),
        "Color::WHITE directly on raw c.danger fails WCAG AA in dark themes (use solid_danger_fill): {white_on_raw_danger:?}"
    );
    assert!(
        translucent_muted_text.is_empty(),
        "Translucent text_muted fails WCAG AA (use opaque c.text_muted): {translucent_muted_text:?}"
    );
    assert!(
        raw_semantic_text.is_empty(),
        "Raw c.warning/c.success text fails WCAG AA in light themes (use tone_ink): {raw_semantic_text:?}"
    );
    assert!(
        faint_info_text.is_empty(),
        "Non-disabled c.text_faint text fails WCAG AA (use c.text_muted): {faint_info_text:?}"
    );
    assert!(
        overlay_transition_missing.is_empty(),
        "Anchored overlays must carry the popover enter and exit themselves (overlay_surface(t, overlay()) or .exit(popover_exit(..)) on the overlay) (Rule 6): {overlay_transition_missing:?}"
    );
    assert!(
        hand_built_menu_panels.is_empty(),
        "A popup of OptionRows builds its panel with option_row::menu_surface and its section labels with OptionHeading (Rule 7): {hand_built_menu_panels:?}"
    );
}

/// Key names the kit matches key events against: words, but the platform's, not the app's.
const KEY_NAMES: &[&str] = &[
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "Backspace",
    "Delete",
    "End",
    "Enter",
    "Escape",
    "Home",
    "PageDown",
    "PageUp",
    "Space",
    "Tab",
];

/// A string literal of the kit's source, as written between its quotes.
#[derive(Debug, PartialEq)]
struct Literal<'a> {
    body: &'a str,
    /// It is the text of a call that shows or speaks words (`label(..)`, `Text::new(..)`), a
    /// field of that name, or what a function of that name returns.
    spoken: bool,
}

/// The string literals of `code` (comments and tests already stripped), leaving out those a
/// call that never reaches a person takes.
fn string_literals(code: &str) -> Vec<Literal<'_>> {
    /// What a literal sits inside: a call's parentheses (and which argument), brackets, or a
    /// block (a function's body knows the function's name).
    enum Frame<'a> {
        Call(&'a str, usize),
        Brackets,
        Block(Option<&'a str>),
    }
    let bytes = code.as_bytes();
    let mut frames: Vec<Frame> = Vec::new();
    let mut next_fn: Option<&str> = None;
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(lit) = literal_at(code, i) {
            // The innermost call, block or field that decides what the literal is for.
            let line = &code[code[..i].rfind('\n').map_or(0, |p| p + 1)..i];
            let owner = frames.iter().rev().find_map(|frame| match *frame {
                Frame::Call(name, arg) if !PASSES_TEXT_ON.contains(&name) => Some((name, arg)),
                Frame::Block(Some(name)) => Some((name, usize::MAX)),
                _ => None,
            });
            let unspoken = owner.is_some_and(|(name, _)| UNSPOKEN_CALLS.contains(&name));
            if lit.is_str && !unspoken {
                let spoken = field_speaks(line)
                    || binding_speaks(line)
                    || owner.is_some_and(|(name, arg)| match name.strip_suffix("::new") {
                        Some(ty) => WORDS_ARG_OF_NEW.contains(&(ty, arg)),
                        None => speaks(name),
                    });
                out.push(Literal {
                    body: &code[lit.body],
                    spoken,
                });
            }
            i = lit.end;
            continue;
        }
        match bytes[i] {
            b'(' => {
                let name_len = code[..i]
                    .bytes()
                    .rev()
                    .take_while(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b':' | b'!'))
                    .count();
                frames.push(Frame::Call(&code[i - name_len..i], 0));
            }
            b',' => {
                if let Some(Frame::Call(_, arg)) = frames.last_mut() {
                    *arg += 1;
                }
            }
            b'[' => frames.push(Frame::Brackets),
            b'{' => frames.push(Frame::Block(next_fn.take())),
            b')' | b']' | b'}' => {
                frames.pop();
            }
            b';' if matches!(frames.last(), None | Some(Frame::Block(_))) => next_fn = None,
            b'f' if code[i..].starts_with("fn ")
                && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_')) =>
            {
                let name = code[i + 3..].trim_start();
                let len = name
                    .bytes()
                    .take_while(|&c| c.is_ascii_alphanumeric() || c == b'_')
                    .count();
                next_fn = Some(&name[..len]);
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// Calls whose result is the text they take, so the call around them decides: formatting, an
/// owned copy, an option, and a tuple's or group's bare parentheses.
const PASSES_TEXT_ON: &[&str] = &["", "format!", "Some", "String::from", "Cow::Borrowed"];

/// Calls only a developer reads: keys, panic and assertion messages, build-time paths.
const UNSPOKEN_CALLS: &[&str] = &[
    "key",
    "Key::from",
    "expect",
    "panic!",
    "unreachable!",
    "assert!",
    "assert_eq!",
    "debug_assert!",
    "debug_assert_eq!",
    "env!",
    "include_str!",
];

/// Constructors and the argument that holds the words they show (the others are keys, tones
/// and icons).
const WORDS_ARG_OF_NEW: &[(&str, usize)] = &[
    ("Text", 0),
    ("Tag", 0),
    ("Toast", 1),
    ("Button", 1),
    ("IconButton", 1),
    ("Checkbox", 1),
    ("Switch", 1),
    ("Link", 1),
    ("Banner", 2),
];

/// Whether a method, field or function of this name holds text a person reads or hears.
fn speaks(name: &str) -> bool {
    const WORDS: &[&str] = &[
        "label",
        "text",
        "placeholder",
        "tooltip",
        "title",
        "subtitle",
        "hint",
        "caption",
        "description",
        "heading",
        "announce",
        "message",
        "summary",
    ];
    /// Functions returning tables of words a person reads or types: the emoji names and search
    /// words.
    const WORD_TABLES: &[&str] = &["default_emojis"];
    let last = name.rsplit("::").next().unwrap_or(name);
    WORD_TABLES.contains(&last)
        || WORDS.iter().any(|w| {
            last.strip_suffix(w)
                .is_some_and(|head| head.is_empty() || head.ends_with('_'))
        })
}

/// Whether the line before a literal sets a field that holds words: `label: "…"`.
fn field_speaks(before: &str) -> bool {
    let Some(head) = before.trim_end().strip_suffix(':') else {
        return false;
    };
    let len = head
        .bytes()
        .rev()
        .take_while(|&c| c.is_ascii_alphanumeric() || c == b'_')
        .count();
    !head.ends_with(':') && len > 0 && speaks(&head[head.len() - len..])
}

/// Whether the line before a literal binds it to a name that holds words, `let hint = "…"`, so
/// a literal handed on through a local is judged as the call it reaches would be.
fn binding_speaks(before: &str) -> bool {
    let Some(head) = before.trim_end().strip_suffix('=') else {
        return false;
    };
    if head.ends_with(['=', '!', '<', '>']) {
        return false;
    }
    let Some(at) = head.rfind("let ") else {
        return false;
    };
    if head[..at]
        .bytes()
        .next_back()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return false;
    }
    let binding = head[at + 4..].trim_start();
    let binding = binding.strip_prefix("mut ").unwrap_or(binding);
    let len = binding
        .bytes()
        .take_while(|&c| c.is_ascii_alphanumeric() || c == b'_')
        .count();
    let rest = binding[len..].trim_start();
    len > 0 && (rest.is_empty() || rest.starts_with(':')) && speaks(&binding[..len])
}

/// Whether a literal's text reads as English a person would see or hear: a capitalised word,
/// or two words with a space between them. Placeholders, markup and key names are not.
fn reads_as_english(body: &str) -> bool {
    if body.contains('<') || KEY_NAMES.contains(&body) {
        return false;
    }
    let mut text = String::with_capacity(body.len());
    let mut depth = 0usize;
    for ch in body.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => text.push(ch),
            _ => {}
        }
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.chars().count() >= 2)
        .collect();
    let capitalised = words.iter().any(|w| {
        let mut cs = w.chars();
        cs.next().is_some_and(char::is_uppercase) && cs.all(char::is_lowercase)
    });
    capitalised || (!words.is_empty() && text.contains(' '))
}

/// `code` with the bodies of its `Debug` impls blanked: what they write is for developers.
fn strip_debug_impls(code: &str) -> String {
    let mut out = code.to_string();
    let mut from = 0;
    while let Some(at) = out[from..].find("Debug for ").map(|p| p + from) {
        let Some(open) = out[at..].find('{').map(|p| p + at) else {
            break;
        };
        let mut depth = 0usize;
        let mut close = out.len();
        for (i, b) in out.bytes().enumerate().skip(open) {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.replace_range(open + 1..close, "");
        from = open + 1;
    }
    out
}

/// Literals that read as words but are notation, the same in every language: CSS colour and
/// easing values a field shows and takes back, and JSON's literal names.
const NOT_ENGLISH: &[&str] = &[
    "src/color_input.rs: \"hsl({h}°, {s}%, {l}%)\"",
    "src/color_input.rs: \"rgb({r}, {g}, {b})\"",
    "src/curve_editor.rs: \"cubic-bezier({:.2}, {:.2}, {:.2}, {:.2})\"",
    "src/json_viewer.rs: \"false\"",
    "src/json_viewer.rs: \"null\"",
    "src/json_viewer.rs: \"true\"",
];

/// Whether a literal holds English: any word handed to a call that shows or speaks it, else
/// text that reads as English on its own.
fn is_english(lit: &Literal) -> bool {
    if !lit.spoken {
        return reads_as_english(lit.body);
    }
    if lit.body.contains('<') {
        return false;
    }
    let mut chars = lit.body.chars();
    let mut depth = 0usize;
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 && ch.is_alphabetic() => return true,
            _ => {}
        }
    }
    false
}

/// The kit has no words of its own: the app passes every label, name and hint (a required
/// parameter, or a `<Component>Labels` struct). English still in `kit/src` is a debt listed in
/// `tests/english_baseline.txt`, one line per copy of a literal in a file; the list may only
/// shrink. More copies of a literal than the list has fail, and so do fewer (delete the lines).
#[test]
fn kit_source_has_no_new_english() {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect_rs_files(&manifest.join("src"), &mut files);
    files.sort();

    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for path in &files {
        let rel = path.strip_prefix(manifest).unwrap().to_string_lossy();
        let code = strip_debug_impls(&strip_comments_and_tests(
            &std::fs::read_to_string(path).expect("read source"),
        ));
        for lit in string_literals(&code) {
            if is_english(&lit) {
                *found.entry(format!("{rel}: \"{}\"", lit.body)).or_default() += 1;
            }
        }
    }
    for notation in NOT_ENGLISH {
        assert!(
            found.remove(*notation).is_some(),
            "{notation} is no longer in kit/src; delete it from NOT_ENGLISH"
        );
    }

    let baseline_text = std::fs::read_to_string(manifest.join("tests/english_baseline.txt"))
        .expect("read english_baseline.txt");
    let mut baseline: BTreeMap<String, usize> = BTreeMap::new();
    for line in baseline_text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        *baseline.entry(line.to_string()).or_default() += 1;
    }

    let keys: BTreeSet<&String> = found.keys().chain(baseline.keys()).collect();
    let (mut more, mut fewer) = (Vec::new(), Vec::new());
    for key in keys {
        let now = found.get(key).copied().unwrap_or(0);
        let was = baseline.get(key).copied().unwrap_or(0);
        let line = format!("{key}  ({now} in the source, {was} in the list)");
        match now.cmp(&was) {
            std::cmp::Ordering::Greater => more.push(line),
            std::cmp::Ordering::Less => fewer.push(line),
            std::cmp::Ordering::Equal => {}
        }
    }
    assert!(
        more.is_empty(),
        "English in kit/src that the app should pass in (a constructor parameter or a \
         <Component>Labels struct):\n{}",
        more.join("\n")
    );
    assert!(
        fewer.is_empty(),
        "English in tests/english_baseline.txt that kit/src no longer has as often; delete \
         lines until the counts match:\n{}",
        fewer.join("\n")
    );
}

#[test]
fn the_english_scan_tells_words_from_keys() {
    let code = r##"
let a = text("No matches");
let b = format!("{}, {n} unread", label);
let c = row().key(format!("{}:clear", key));
let d = matches!(k, "ArrowDown");
let e = "{k}-tab-{i}";
let f = r#"<path d="M0 0"/>"#;
let g = x.expect("Theme has a scheme");
let h = "png";
let q = '"'; let i = "two words";
let j = el().label("close");
let k = text("copied").color(c.text_faint);
let l = Button::new("ok-btn", "OK");
let m = IconButton::new("x", "dismiss", Builtin::X).tooltip(format!("{n} left"));
let mk = row().key(format!(
    "{}:clear row",
    k,
));
let n = el().aria_label(
    "menu",
);
let o = text("{n}").key("open").icon("search");
let p = Toggle { title: "on", id: "kind" };
let hint = "work@studio.dev"; let kind = "plain";
fn label(self) -> &'static str { match self { A => "alpha", B => "{n}" } }
fn default_emojis() -> Vec<E> { let raw = [("👍", "thumbs-up", &["yes"])]; to_items(&raw) }
fn id(self) -> &'static str { "beta" }
"##;
    let english: Vec<&str> = string_literals(code)
        .iter()
        .filter(|l| is_english(l))
        .map(|l| l.body)
        .collect();
    assert_eq!(
        english,
        [
            "No matches",
            "{}, {n} unread",
            "two words",
            "close",
            "copied",
            "OK",
            "dismiss",
            "{n} left",
            "menu",
            "on",
            "work@studio.dev",
            "alpha",
            "thumbs-up",
            "yes",
        ]
    );
}

#[test]
fn button_loading_and_icon_button_press_motion() {
    use weft::{Point, row};
    use weft_gfx::Cmd;
    use weft_kit::foundations::Press;
    use weft_kit::{Button, IconButton};

    struct S;
    fn view(_: &S, cx: &Cx) -> El<S> {
        row()
            .pad(16.0)
            .gap(16.0)
            .child(Button::new("b-norm", "Save").on_press(|_, _| {}).build(cx))
            .child(
                Button::new("b-load", "Saving")
                    .loading(true)
                    .on_press(|_, _| {})
                    .build(cx),
            )
            .child(
                IconButton::new("b-icon", "Close", Builtin::Close)
                    .on_press(|_, _| {})
                    .build(cx),
            )
    }

    let scale_for = |key: &str| -> Option<f32> {
        let mut rt = Runtime::new(S, view, (420.0, 120.0), 1.0, false);
        rt.frame();
        let rect = rt.rect_of(key).expect("button rect");
        let c: Point = rect.center();
        rt.pointer_move(c.x, c.y);
        rt.pointer_down(c.x, c.y);
        rt.advance(0.5);
        let dl = rt.frame();
        dl.cmds.iter().find_map(|cmd| match cmd {
            Cmd::PushLayer(layer)
                if (layer.bounds.x - rect.x).abs() <= 1.0
                    && (layer.bounds.y - rect.y).abs() <= 1.0
                    && (layer.bounds.w - rect.w).abs() <= 1.0
                    && (layer.bounds.h - rect.h).abs() <= 1.0
                    && (layer.transform.m[0] - 1.0).abs() > 0.001 =>
            {
                Some(layer.transform.m[0])
            }
            _ => None,
        })
    };

    let s_norm = scale_for("b-norm").expect("normal Button must press-scale");
    assert!(
        (s_norm - Press::Standard.scale()).abs() <= 0.01,
        "Button press scale {s_norm:.3} != Press::Standard"
    );

    let s_icon = scale_for("b-icon").expect("IconButton must press-scale");
    assert!(
        (s_icon - Press::Compact.scale()).abs() <= 0.01,
        "IconButton press scale {s_icon:.3} != Press::Compact"
    );

    assert_eq!(
        scale_for("b-load"),
        None,
        "loading(true) Button must NOT apply pressed_scale"
    );
}

#[test]
fn active_command_and_multiselect_rows_do_not_dim_on_hover() {
    use weft_gfx::{Cmd, Paint};
    use weft_kit::{MultiSelect, MultiSelectLabels, MultiSelectModel, MultiSelectOption};

    struct S {
        cmd: CommandModel,
        ms: MultiSelectModel,
        sel: Vec<String>,
    }
    fn view(s: &S, cx: &Cx) -> El<S> {
        col()
            .w(360.0)
            .pad(12.0)
            .gap(16.0)
            .child(
                Command::new("cmd", &s.cmd, |st: &mut S| &mut st.cmd)
                    .group(CommandGroup::new(
                        "Actions",
                        [
                            CommandItem::new("open", "Open").icon(Builtin::Folder),
                            CommandItem::new("save", "Save"),
                        ],
                    ))
                    .on_select(|_, _, _| {})
                    .build(cx),
            )
            .child(
                MultiSelect::new(
                    "ms",
                    MultiSelectLabels {
                        name: "Tags".into(),
                        ..MultiSelectLabels::default()
                    },
                    [
                        MultiSelectOption::new("rust", "Rust").icon(Builtin::Zap),
                        MultiSelectOption::new("gpu", "GPU"),
                    ],
                    s.sel.clone(),
                )
                .bind(&s.ms, |st: &mut S| &mut st.ms)
                .on_change(|st: &mut S, _, next| st.sel = next)
                .build(cx),
            )
    }

    let row_fill_alpha = |dl: &weft::DisplayList, rect: weft::Rect| -> f32 {
        dl.cmds
            .iter()
            .filter_map(|cmd| match cmd {
                Cmd::Rect {
                    rect: r,
                    paint: Paint::Solid(col),
                    ..
                } if (r.x - rect.x).abs() <= 1.0
                    && (r.y - rect.y).abs() <= 1.0
                    && (r.w - rect.w).abs() <= 1.0
                    && (r.h - rect.h).abs() <= 1.0 =>
                {
                    Some(col.a)
                }
                _ => None,
            })
            .next_back()
            .unwrap_or(0.0)
    };

    for theme in [Theme::dark(), Theme::light()] {
        // Test Command first with MultiSelect closed so no overlay sits above Command rows
        let mut rt = Runtime::new(
            S {
                cmd: CommandModel::new(),
                ms: MultiSelectModel::new(),
                sel: vec![],
            },
            view,
            (420.0, 520.0),
            1.0,
            false,
        );
        rt.set_theme(theme.clone());
        rt.advance(1.0);
        let resting_dl = rt.frame().clone();
        let cmd_r = rt.rect_of("cmd:item:open").expect("active command row");
        let cmd_rest_a = row_fill_alpha(&resting_dl, cmd_r);
        assert!(
            cmd_rest_a > 0.05,
            "cmd:item:open resting fill should be visibly selected, got alpha={cmd_rest_a}"
        );
        rt.pointer_move(cmd_r.center().x, cmd_r.center().y);
        rt.advance(0.5);
        let hover_dl = rt.frame().clone();
        let cmd_hover_a = row_fill_alpha(&hover_dl, cmd_r);
        assert!(
            cmd_hover_a > cmd_rest_a + 0.01,
            "cmd:item:open dimmed on hover: rest_alpha={cmd_rest_a:.3}, hover_alpha={cmd_hover_a:.3}"
        );

        // Now open MultiSelect and verify its highlighted option does not dim on hover
        rt.update(|s, _| s.ms.open());
        rt.pointer_move(0.0, 0.0);
        rt.advance(1.0);
        let ms_rest_dl = rt.frame().clone();
        let ms_r = rt.rect_of("ms:opt:rust").expect("active multiselect row");
        let ms_rest_a = row_fill_alpha(&ms_rest_dl, ms_r);
        assert!(
            ms_rest_a > 0.05,
            "ms:opt:rust resting fill should be visibly selected, got alpha={ms_rest_a}"
        );
        rt.pointer_move(ms_r.center().x, ms_r.center().y);
        rt.advance(0.5);
        let ms_hover_dl = rt.frame().clone();
        let ms_hover_a = row_fill_alpha(&ms_hover_dl, ms_r);
        assert!(
            ms_hover_a > ms_rest_a + 0.01,
            "ms:opt:rust dimmed on hover: rest_alpha={ms_rest_a:.3}, hover_alpha={ms_hover_a:.3}"
        );
    }
}

#[test]
fn rail_alignment_across_mixed_icon_lists_and_test_results() {
    use weft_gfx::Cmd;
    use weft_kit::{TestCaseEntry, TestCaseStatus, TestResultsPanel};

    struct S {
        cmd: CommandModel,
    }
    fn view(s: &S, cx: &Cx) -> El<S> {
        col()
            .w(420.0)
            .pad(12.0)
            .gap(16.0)
            .child(
                TestResultsPanel::new(
                    "trp",
                    "Suite",
                    [
                        TestCaseEntry::new("pass", "parser_ok", TestCaseStatus::Passed, 12),
                        TestCaseEntry::new("fail", "layout_err", TestCaseStatus::Failed, 140)
                            .with_failure("mismatch", []),
                    ],
                    None,
                )
                .build(cx),
            )
            .child(
                Command::new("cmd-mix", &s.cmd, |st: &mut S| &mut st.cmd)
                    .group(CommandGroup::new(
                        "Mix",
                        [
                            CommandItem::new("with-ico", "Alpha").icon(Builtin::Folder),
                            CommandItem::new("no-ico", "Beta"),
                        ],
                    ))
                    .build(cx),
            )
            .child(text("anchor").key("mix-anchor"))
            .child(
                PopupList::new(
                    "pop-mix",
                    "mix-anchor",
                    "Mix",
                    vec![
                        PopupItem::new("a", "First").icon(Builtin::Folder),
                        PopupItem::new("b", "Second"),
                    ],
                )
                .build(cx),
            )
    }

    let mut rt = Runtime::new(
        S {
            cmd: CommandModel::new(),
        },
        view,
        (460.0, 620.0),
        1.0,
        false,
    );
    rt.advance(1.0);
    let dl = rt.frame().clone();

    let first_text_x_in = |rect: weft::Rect| -> f32 {
        dl.cmds
            .iter()
            .filter_map(|cmd| match cmd {
                Cmd::Text { origin, .. }
                    if origin.x >= rect.x - 0.5
                        && origin.x <= rect.right() + 0.5
                        && origin.y >= rect.y - 0.5
                        && origin.y <= rect.bottom() + 0.5 =>
                {
                    Some(origin.x)
                }
                _ => None,
            })
            .min_by(|a, b| a.total_cmp(b))
            .expect("text inside row")
    };

    // Mixed-icon Command rows share identical label X rail
    let cmd_a = rt.rect_of("cmd-mix:item:with-ico").unwrap();
    let cmd_b = rt.rect_of("cmd-mix:item:no-ico").unwrap();
    let cmd_xa = first_text_x_in(cmd_a);
    let cmd_xb = first_text_x_in(cmd_b);
    assert!(
        (cmd_xa - cmd_xb).abs() <= 0.5,
        "Command mixed-icon label rail misaligned: with_icon={cmd_xa:.1} no_icon={cmd_xb:.1}"
    );

    // Mixed-icon PopupList rows share identical label X rail
    let pop_a = rt.rect_of("pop-mix:a").unwrap();
    let pop_b = rt.rect_of("pop-mix:b").unwrap();
    let pop_xa = first_text_x_in(pop_a);
    let pop_xb = first_text_x_in(pop_b);
    assert!(
        (pop_xa - pop_xb).abs() <= 0.5,
        "PopupList mixed-icon label rail misaligned: with_icon={pop_xa:.1} no_icon={pop_xb:.1}"
    );

    // TestResultsPanel passing and failing rows align duration right edges identically
    let last_text_right_in = |rect: weft::Rect| -> f32 {
        dl.cmds
            .iter()
            .filter_map(|cmd| match cmd {
                Cmd::Text { origin, layout, .. }
                    if origin.x >= rect.x - 0.5
                        && origin.x <= rect.right() + 0.5
                        && origin.y >= rect.y - 0.5
                        && origin.y <= rect.bottom() + 0.5 =>
                {
                    Some(origin.x + layout.size.w)
                }
                _ => None,
            })
            .max_by(|a, b| a.total_cmp(b))
            .expect("duration text inside row")
    };
    let tr_pass = rt.rect_of("trp-row-pass").unwrap();
    let tr_fail = rt.rect_of("trp-row-fail").unwrap();
    let dur_pass_right = last_text_right_in(tr_pass);
    let dur_fail_right = last_text_right_in(tr_fail);
    assert!(
        (dur_pass_right - dur_fail_right).abs() <= 1.0,
        "TestResultsPanel duration rail zig-zags: pass_right={dur_pass_right:.1} fail_right={dur_fail_right:.1}"
    );
}

#[test]
fn floating_overlays_use_overlay_border_in_dark_theme() {
    use weft_gfx::Cmd;
    use weft_kit::CommandPalette;

    struct S {
        dp: DatePickerModel,
        cmd: CommandModel,
    }
    fn view(s: &S, cx: &Cx) -> El<S> {
        let [scrim, palette] = CommandPalette::new(
            "pal",
            Command::new("pal-cmd", &s.cmd, |st: &mut S| &mut st.cmd)
                .group(CommandGroup::new("Go", [CommandItem::new("home", "Home")])),
        )
        .build(cx);
        col()
            .pad(16.0)
            .child(DatePicker::new("dp", "Date", &s.dp, |st: &mut S| &mut st.dp).build(cx))
            .child(scrim)
            .child(palette)
    }

    let mut dp = DatePickerModel::new(DateValue::new(2026, 12, 4));
    dp.toggle();
    let mut rt = Runtime::new(
        S {
            dp,
            cmd: CommandModel::new(),
        },
        view,
        (720.0, 560.0),
        1.0,
        false,
    );
    let dark = Theme::dark();
    rt.set_theme(dark.clone());
    rt.advance(1.0);
    let dl = rt.frame().clone();

    let mut border_of = |key: &str| -> Color {
        let r = rt.rect_of(key).expect("overlay rect");
        dl.cmds
            .iter()
            .find_map(|cmd| match cmd {
                Cmd::Border { rect, colors, .. }
                    if (rect.x - r.x).abs() <= 1.5
                        && (rect.y - r.y).abs() <= 1.5
                        && (rect.w - r.w).abs() <= 1.5
                        && (rect.h - r.h).abs() <= 1.5 =>
                {
                    Some(colors.top)
                }
                _ => None,
            })
            .expect("overlay border cmd")
    };

    assert_eq!(
        border_of("dp:ov"),
        dark.colors.line_strong,
        "DatePicker floating calendar must use overlay_border (line_strong in dark mode)"
    );
    assert_eq!(
        border_of("pal-cmd"),
        dark.colors.line_strong,
        "CommandPalette floating box must use overlay_border (line_strong in dark mode)"
    );
}

#[test]
fn wcag_aa_contrast_holds_across_all_theme_presets() {
    use weft_kit::foundations::tone_ink;

    let presets = [
        ("light", Theme::light()),
        ("dark", Theme::dark()),
        ("classic_light", Theme::classic_light()),
        ("classic_dark", Theme::classic_dark()),
        ("penta_light", Theme::penta_light()),
        ("penta_dark", Theme::penta_dark()),
    ];

    for (name, t) in presets {
        let c = &t.colors;
        let danger_bg = if t.scheme.is_dark() {
            c.danger.mix(Color::BLACK, 0.25)
        } else {
            c.danger
        };
        let white_on_danger = Color::WHITE.contrast(danger_bg);
        assert!(
            white_on_danger >= 4.5,
            "{name}: Color::WHITE on solid_danger_fill contrast {white_on_danger:.2} < 4.5"
        );

        for (surf_name, surf) in [("page", c.page), ("raised", c.raised), ("sunken", c.sunken)] {
            let muted_cr = c.text_muted.contrast(surf);
            assert!(
                muted_cr >= 4.5,
                "{name}/{surf_name}: text_muted contrast {muted_cr:.2} < 4.5"
            );
            for tone in [Tone::Success, Tone::Warning, Tone::Danger] {
                let ink_cr = tone_ink(&t, tone).contrast(surf);
                assert!(
                    ink_cr >= 4.5,
                    "{name}/{surf_name}: tone_ink({tone:?}) contrast {ink_cr:.2} < 4.5"
                );
            }
        }
    }
}

#[test]
fn layer_dependency_boundaries_are_respected() {
    use std::collections::HashMap;
    use std::fs;
    use std::path::Path;

    // Layer 1: foundations < Layer 2: primitives < Layer 3: controls & dataviz
    // < Layer 4: modules < Layer 5: blocks
    let layers: [(u8, &[&str]); 5] = [
        (
            1,
            &[
                "look",
                "choice",
                "headless",
                "selection",
                "typography",
                "icon_provider",
                "glyphs",
            ],
        ),
        (
            2,
            &[
                "action_bar",
                "arrow",
                "focus_trap",
                "logo_loader",
                "visually_hidden",
                "dropdown",
                "header_menu",
                "info_tip",
                "nav",
                "nav_icon",
                "page_tabs",
                "scroll_to_top",
                "tab_bar",
                "effects",
                "animation",
                "avatar",
                "background",
                "block_quote",
                "book",
                "brand_marks",
                "breakpoint",
                "breadcrumb",
                "button",
                "fade",
                "flex",
                "grid",
                "inline_code",
                "logo",
                "mask",
                "section",
                "card",
                "code_block",
                "containers",
                "context_menu",
                "description_list",
                "dialog",
                "disclosure",
                "divider",
                "dock",
                "file_kind",
                "heading_link",
                "hover",
                "input_shell",
                "kbd",
                "kinetic",
                "link",
                "menubar",
                "notes",
                "ops_alarms",
                "option_row",
                "pagination",
                "persona",
                "popconfirm",
                "popover",
                "popup_list",
                "progress",
                "result_view",
                "save_bar",
                "scroll_bar",
                "scroll_progress",
                "scroll_lock",
                "scroller",
                "infinite_scroll",
                "segment_track",
                "shaders",
                "showcase",
                "sidebar",
                "split",
                "status_bar",
                "status_indicator",
                "strength",
                "surface",
                "tab_group",
                "tabs",
                "tag",
                "tactile",
                "teaching_bubble",
                "titlebar",
                "toast",
                "toolbar",
                "tooltip",
            ],
        ),
        (
            3,
            &[
                "alignment_matrix",
                "angle_slider",
                "check",
                "color_input",
                "color_picker",
                "color_wheel",
                "combo",
                "curve_editor",
                "date_picker",
                "date_range",
                "dropzone",
                "field",
                "filter_bar",
                "find_bar",
                "gradient_editor",
                "inline_edit",
                "input_otp",
                "knob",
                "multi_select",
                "number_input",
                "radio_cards",
                "range_slider",
                "search",
                "segmented",
                "segments",
                "theme_switcher",
                "select",
                "shortcut_recorder",
                "signature_pad",
                "slider",
                "sortable",
                "split_button",
                "tag_input",
                "text_input",
                "time_field",
                "toggle",
                "transfer",
                "color_button",
                "chart",
                "line_chart",
                "chart_parts",
                "data_theme",
                "breakdown_list",
                "heatmap_grid",
                "check_tree",
                "dataviz_charts",
                "dataviz_ext",
                "diff",
                "diff_view",
                "donut_chart",
                "gantt",
                "gauge",
                "geo_map",
                "heatmap",
                "json_viewer",
                "log_viewer",
                "meter",
                "org_chart",
                "slope_waterfall",
                "table",
                "table_cells",
                "telemetry",
                "telemetry_deck",
                "timeline",
                "trace_waterfall",
                "tree",
                "tree_table",
            ],
        ),
        (
            4,
            &[
                "agent_chat",
                "agent_studio",
                "agent_telemetry",
                "agent_ui",
                "ai_mascot",
                "ai_ops",
                "annotated_image",
                "ansi_terminal",
                "app_patterns",
                "attachment",
                "board",
                "calendar",
                "calendar_schedule",
                "catalog_picker",
                "chat_ui",
                "form",
                "fieldset",
                "submit_button",
                "code_editor",
                "command",
                "commerce_nav",
                "compare_slider",
                "composer",
                "desktop_pro",
                "doc_comments",
                "document_meta",
                "enterprise",
                "genui",
                "hotkey_sheet",
                "image_zoom",
                "inspector",
                "kanban",
                "mdx",
                "media",
                "media_view",
                "schematic",
                "media_upload",
                "mega_menu",
                "motion_kit",
                "node_graph",
                "og_card",
                "page",
                "prefs_tree",
                "prompt_grid",
                "scene3d",
                "router",
                "schema",
                "settings",
                "shell_viz",
                "mascot_panel",
                "style_overlay",
                "style_panel",
                "rich_text_editor",
                "social",
                "studio_collab",
                "suggest",
                "agent_trace",
                "checklist",
                "question_wizard",
                "stacktrace",
                "suggestions",
                "terminal",
                "tile_map",
                "tokens_suite",
                "tsp",
                "waveform",
                "workspace",
                "zoom_pan",
            ],
        ),
        (5, &["showcase_blocks", "templates"]),
    ];

    let mut map: HashMap<&str, u8> = HashMap::new();
    for (lvl, mods) in layers {
        for &m in mods {
            map.insert(m, lvl);
        }
    }

    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    // Parse crate-root `pub use <mod>::...;` from kit/src/lib.rs so `use crate::Symbol`
    // re-exports are also resolved back to their owning module and layer.
    let lib_src =
        strip_comments_and_tests(&fs::read_to_string(src_dir.join("lib.rs")).expect("lib.rs"));
    let mut reexport_owner: HashMap<String, String> = HashMap::new();
    let mut lib_rest = lib_src.as_str();
    while let Some(pos) = lib_rest.find("pub use ") {
        let after = &lib_rest[pos + 8..];
        let Some(semi) = after.find(';') else {
            break;
        };
        let stmt = after[..semi].trim();
        if let Some((mod_part, sym_part)) = stmt.split_once("::") {
            let mod_name = mod_part.trim().trim_start_matches("crate::");
            if map.contains_key(mod_name) {
                let inner = sym_part
                    .trim()
                    .trim_start_matches('{')
                    .trim_end_matches('}');
                for item in inner.split(',') {
                    let ident = item.split(" as ").last().unwrap_or("").trim();
                    if !ident.is_empty()
                        && ident.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        reexport_owner.insert(ident.to_string(), mod_name.to_string());
                    }
                }
            }
        }
        lib_rest = &after[semi + 1..];
    }

    let check_dep = |src_layer: u8,
                     stem: &str,
                     ident: &str,
                     map: &HashMap<&str, u8>,
                     reexport_owner: &HashMap<String, String>,
                     violations: &mut Vec<String>| {
        let resolved_mod = if map.contains_key(ident) {
            Some(ident)
        } else {
            reexport_owner.get(ident).map(String::as_str)
        };
        if let Some(dep) = resolved_mod
            && let Some(&dep_layer) = map.get(dep)
            && dep_layer > src_layer
        {
            violations.push(format!(
                "L{src_layer} `{stem}` imports higher L{dep_layer} `{dep}` (via `{ident}`)"
            ));
        }
    };

    let mut unassigned = Vec::new();
    let mut violations = Vec::new();

    // Every `.rs` file under kit/src: a file in a folder (`effects/blob.rs`) belongs to the
    // module named by the folder and has its layer; its `super::` is that module (the same
    // layer), except in the folder's `mod.rs`, where it is the crate.
    let mut files = Vec::new();
    let mut dirs = vec![src_dir.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).expect("read kit/src") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }
    files.sort();

    for path in files {
        let rel = path.strip_prefix(&src_dir).unwrap();
        let module = rel
            .components()
            .next()
            .unwrap()
            .as_os_str()
            .to_string_lossy()
            .trim_end_matches(".rs")
            .to_string();
        if module == "lib" {
            continue;
        }
        let nested = rel.components().count() > 1;
        let stem = rel.with_extension("").to_string_lossy().to_string();
        let Some(&src_layer) = map.get(module.as_str()) else {
            unassigned.push(stem);
            continue;
        };
        let raw_text = fs::read_to_string(&path).expect("read");
        let code = strip_comments_and_tests(&raw_text);

        // Check `crate::...` and `super::...` references, including grouped `{a, b::C}` imports.
        let prefixes: &[&str] = if nested && !path.ends_with("mod.rs") {
            &["crate::"]
        } else {
            &["crate::", "super::"]
        };
        for &prefix in prefixes {
            let mut rest = code.as_str();
            while let Some(pos) = rest.find(prefix) {
                let after = &rest[pos + prefix.len()..];
                if after.starts_with('{') {
                    // Find matching closing brace for grouped import
                    let mut depth = 0usize;
                    let mut end = after.len();
                    for (idx, ch) in after.char_indices() {
                        match ch {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    end = idx;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    let group = &after[1..end];
                    // Split top-level comma entries inside `{ ... }`
                    let mut gdepth = 0usize;
                    let mut seg_start = 0usize;
                    for (idx, ch) in group.char_indices() {
                        match ch {
                            '{' => gdepth += 1,
                            '}' => gdepth = gdepth.saturating_sub(1),
                            ',' if gdepth == 0 => {
                                let head = group[seg_start..idx]
                                    .trim()
                                    .split("::")
                                    .next()
                                    .unwrap_or("")
                                    .trim();
                                check_dep(
                                    src_layer,
                                    &stem,
                                    head,
                                    &map,
                                    &reexport_owner,
                                    &mut violations,
                                );
                                seg_start = idx + 1;
                            }
                            _ => {}
                        }
                    }
                    let tail = group[seg_start..]
                        .trim()
                        .split("::")
                        .next()
                        .unwrap_or("")
                        .trim();
                    if !tail.is_empty() {
                        check_dep(
                            src_layer,
                            &stem,
                            tail,
                            &map,
                            &reexport_owner,
                            &mut violations,
                        );
                    }
                    rest = &after[end.min(after.len())..];
                } else {
                    let dep_end = after
                        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                        .unwrap_or(after.len());
                    let dep = &after[..dep_end];
                    check_dep(
                        src_layer,
                        &stem,
                        dep,
                        &map,
                        &reexport_owner,
                        &mut violations,
                    );
                    rest = &after[dep_end..];
                }
            }
        }
    }

    assert!(
        unassigned.is_empty(),
        "Every kit/src module must belong to a layer (1..=5): {unassigned:?}"
    );
    assert!(
        violations.is_empty(),
        "Upward layer dependency violations found (A < B violated): {violations:?}"
    );
}

#[test]
fn generalized_p2_primitives_and_drilldown_panel_behave_cleanly() {
    use weft_kit::{
        DrilldownAction, DrilldownPanel, DrilldownView, MicroAction, MicroActionBar,
        NotificationStack, PopoverForm, PopoverFormOption, PopoverFormState, StackAlert,
    };

    struct P2State {
        alerts: Vec<StackAlert>,
        expanded: bool,
        form_state: PopoverFormState,
        form_opt: Option<String>,
        last_micro: Option<String>,
        drill_depth: usize,
        last_drill: Option<String>,
    }

    fn view(s: &P2State, cx: &Cx) -> El<P2State> {
        let drill = if s.drill_depth == 0 {
            DrilldownView::new(
                "root",
                "Root",
                "Top level",
                [DrilldownAction::new(
                    "child",
                    "Open child",
                    "Go deeper",
                    Builtin::Shield,
                    true,
                )],
            )
        } else {
            DrilldownView::new(
                "child",
                "Child",
                "Nested level",
                [DrilldownAction::new(
                    "leaf",
                    "Run leaf",
                    "Execute action",
                    Builtin::Zap,
                    false,
                )],
            )
        };

        col()
            .w(480.0)
            .gap(12.0)
            .child(
                NotificationStack::new("ns", s.alerts.clone(), s.expanded)
                    .empty_text("All clear")
                    .on_toggle(|st: &mut P2State, _| st.expanded = !st.expanded)
                    .on_dismiss(|st: &mut P2State, _, id| st.alerts.retain(|a| a.id != id))
                    .build(cx),
            )
            .child(
                PopoverForm::new("pf", "Quick note", s.form_state)
                    .title("Add note")
                    .options(
                        [
                            PopoverFormOption::new("bug", "Bug"),
                            PopoverFormOption::new("doc", "Docs"),
                        ],
                        s.form_opt.clone(),
                    )
                    .body(text("Custom caller body"))
                    .submit_label("Save")
                    .submitted("Saved", Some("Recorded".into()))
                    .reset_label("New")
                    .on_state(|st: &mut P2State, _, next| st.form_state = next)
                    .on_option(|st: &mut P2State, _, id| st.form_opt = Some(id))
                    .build(cx),
            )
            .child(
                MicroActionBar::new(
                    "ma",
                    [
                        MicroAction::new("star", "Star", "42", Builtin::Zap)
                            .active(true)
                            .tone(Tone::Warning),
                        MicroAction::new("pin", "Pin", "Pin", Builtin::Pin),
                    ],
                )
                .label("Item actions")
                .on_press(|st: &mut P2State, _, id| st.last_micro = Some(id))
                .build(cx),
            )
            .child(
                DrilldownPanel::new("dp", drill, s.drill_depth)
                    .on_back(|st: &mut P2State, _| st.drill_depth = 0)
                    .on_select(|st: &mut P2State, _, id| {
                        if id == "child" {
                            st.drill_depth = 1;
                        }
                        st.last_drill = Some(id);
                    })
                    .build(cx),
            )
    }

    let mut rt = Runtime::new(
        P2State {
            alerts: vec![StackAlert::new("a1", "Build", "Done", "now", Tone::Success)],
            expanded: false,
            form_state: PopoverFormState::Closed,
            form_opt: Some("bug".into()),
            last_micro: None,
            drill_depth: 0,
            last_drill: None,
        },
        view,
        (600.0, 900.0),
        1.0,
        false,
    );
    rt.frame();

    // NotificationStack without header_action omits any action button
    assert!(rt.rect_of("ns-action").is_none());
    assert!(rt.press_key("ns-tog"));
    assert!(rt.state().expanded);
    rt.frame();
    assert!(rt.press_key("ns-x-a1"));
    assert!(rt.state().alerts.is_empty());

    // PopoverForm full lifecycle: Closed -> Open -> select option -> Submitted -> Closed
    assert!(rt.press_key("pf-trigger"));
    assert_eq!(rt.state().form_state, PopoverFormState::Open);
    rt.frame();
    assert!(rt.press_key("pf-opt-doc"));
    assert_eq!(rt.state().form_opt.as_deref(), Some("doc"));
    assert!(rt.press_key("pf-submit"));
    assert_eq!(rt.state().form_state, PopoverFormState::Submitted);
    rt.frame();
    assert!(rt.press_key("pf-reset"));
    assert_eq!(rt.state().form_state, PopoverFormState::Closed);

    // MicroActionBar dispatches caller-defined action ids
    assert!(rt.press_key("ma:pin"));
    assert_eq!(rt.state().last_micro.as_deref(), Some("pin"));

    // DrilldownPanel navigates deeper and back
    assert!(rt.press_key("dp-item-child"));
    assert_eq!(rt.state().drill_depth, 1);
    rt.frame();
    assert!(rt.press_key("dp-back"));
    assert_eq!(rt.state().drill_depth, 0);
}

/// The scale the layer of the element with this key is drawn at while a press is held on it;
/// `None` when it is not scaled.
fn held_scale<S: 'static>(rt: &mut Runtime<S>, key: &str) -> Option<f32> {
    use weft_gfx::Cmd;
    let rect = rt.rect_of(key).unwrap_or_else(|| panic!("{key} is there"));
    let c = rect.center();
    rt.pointer_move(c.x, c.y);
    rt.pointer_down(c.x, c.y);
    rt.advance(0.5);
    let dl = rt.frame();
    let scale = dl.cmds.iter().find_map(|cmd| match cmd {
        Cmd::PushLayer(layer)
            if (layer.bounds.x - rect.x).abs() <= 1.0
                && (layer.bounds.y - rect.y).abs() <= 1.0
                && (layer.bounds.w - rect.w).abs() <= 1.0
                && (layer.bounds.h - rect.h).abs() <= 1.0
                && (layer.transform.m[0] - 1.0).abs() > 0.001 =>
        {
            Some(layer.transform.m[0])
        }
        _ => None,
    });
    rt.pointer_up(c.x, c.y);
    rt.advance(0.5);
    rt.frame();
    scale
}

#[test]
fn rows_that_open_sections_or_sit_in_menus_and_trees_never_zoom_but_toolbar_buttons_do() {
    use weft_kit::foundations::Press;
    use weft_kit::{
        Disclosure, Inspector, InspectorRow, InspectorSection, Nav, NavGroup, NavItem, NavModel,
        NavigationRail, OptionRow, RailItem, Sidebar, SidebarModel, SidebarRow, SidebarSection,
        Toolbar, ToolbarItem, Tree, TreeModel, TreeNode,
    };

    struct S {
        tree: TreeModel,
        nav: NavModel,
        sidebar: SidebarModel,
    }
    fn view(s: &S, cx: &Cx) -> El<S> {
        col()
            .w(360.0)
            .gap(8.0)
            .pad(8.0)
            .child(
                Toolbar::new(
                    "tb",
                    "Format",
                    [ToolbarItem::toggle("tb:bold", "Bold", Builtin::Bold, false)
                        .on_press(|_, _| {})],
                )
                .build(cx),
            )
            .child(
                Disclosure::new("disc", "Details", false)
                    .on_press(|_, _| {})
                    .build(cx),
            )
            .child(
                Collapsible::new("coll", "More", false)
                    .body(text("body"))
                    .on_toggle(|_, _, _| {})
                    .build(cx),
            )
            .child(
                Accordion::new("acc", Vec::<String>::new())
                    .item(AccordionItem::text("a", "First", "one"))
                    .on_toggle(|_, _, _| {})
                    .build(cx),
            )
            .child(
                OptionRow::new("opt", "Rename")
                    .on_press(|_, _| {})
                    .build(cx),
            )
            .child(
                Nav::new("nav", "Main")
                    .item(NavItem::new("/home", "Home"))
                    .group(NavGroup::new("g", "Group").item(NavItem::new("/g/a", "A")))
                    .bind(&s.nav, |s: &mut S| &mut s.nav)
                    .on_navigate(|_, _, _| {})
                    .build(cx),
            )
            .child(
                Inspector::new("insp", "Material", "")
                    .section(InspectorSection::new(
                        "shade",
                        "Shading",
                        true,
                        [InspectorRow::new("Roughness", text("0.42"))],
                    ))
                    .on_toggle_section(|_, _, _| {})
                    .build(cx),
            )
            .child(
                Sidebar::new(
                    "side",
                    "Navigation",
                    "Toggle sidebar",
                    [SidebarSection::new(
                        "mail",
                        "Mail",
                        [SidebarRow::new("inbox", "Inbox")],
                    )],
                )
                .bind(&s.sidebar, |s: &mut S| &mut s.sidebar)
                .build(cx),
            )
            .child(
                Tree::new(
                    "tr",
                    "Nodes",
                    &s.tree,
                    |s: &S| &s.tree,
                    |s: &mut S| &mut s.tree,
                )
                .height(80.0)
                .build(cx),
            )
            .child(
                NavigationRail::new(
                    "rail",
                    "Places",
                    [RailItem::new("home", "Home", Builtin::Folder)],
                    "home",
                )
                .on_select(|_, _, _| {})
                .build(cx),
            )
            .child(
                NavigationRail::new(
                    "crail",
                    "Places",
                    [RailItem::new("chat", "Chats", Builtin::Bot)],
                    "chat",
                )
                .compact(true)
                .on_select(|_, _, _| {})
                .build(cx),
            )
    }

    let mut tree = TreeModel::new(false);
    tree.set_roots([TreeNode::branch("root", "Root")]);
    tree.set_children("root", [TreeNode::leaf("leaf", "Leaf")]);
    let s = S {
        tree,
        nav: NavModel::default(),
        sidebar: SidebarModel::default(),
    };
    let mut rt = Runtime::new(s, view, (400.0, 1200.0), 1.0, false);
    rt.frame();

    let toolbar = held_scale(&mut rt, "tb:bold").expect("a toolbar button sinks when held");
    assert!(
        (toolbar - Press::Compact.scale()).abs() <= 0.01,
        "{toolbar}"
    );
    for key in [
        "disc",
        "coll:header",
        "acc:a:header",
        "opt",
        "nav:/home",
        "nav:group:g",
        "insp:sec:shade",
        "side:section:mail",
        "tr:root",
        "rail:r:home",
        "crail:r:chat",
    ] {
        assert_eq!(
            held_scale(&mut rt, key),
            None,
            "{key} must not zoom when held"
        );
    }
}

#[test]
fn every_expandable_moves_with_the_one_expand_motion() {
    use std::path::Path;

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect_rs_files(&manifest.join("src"), &mut files);
    let mut hits = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(manifest)
            .unwrap()
            .to_string_lossy()
            .to_string();
        if rel == "src/look.rs" {
            continue;
        }
        let code = strip_comments_and_tests(&std::fs::read_to_string(&path).unwrap());
        // A header that opens something (`.expanded(..)`) never zooms: only what it opens
        // moves. Kit parts that can be such a header take `.expanded(open)`, which drops the
        // press.
        for (pos, _) in code.match_indices(".press(") {
            let back = &code[..pos];
            let Some(frame) = ["row()", "col()", "el()"]
                .iter()
                .filter_map(|p| back.rfind(p))
                .max()
            else {
                continue;
            };
            if expression_from(&code, frame).contains(".expanded(") {
                let line = code[..pos].lines().count();
                hits.push(format!("{rel}:{line} .press( on an .expanded( header"));
            }
        }
        for (idx, line) in code.lines().enumerate() {
            // The height of what opens eases through `look::disclosure_body` (or
            // `look::eased_height` for content that grows in place); a chevron turns through
            // `look::disclosure_chevron`; a press is `Pressing::press`, never a raw scale.
            for raw in [
                ".ease_height(",
                ".ease_width(",
                ".rotate(if open",
                ".rotate(if is_open",
                ".pressed_scale(",
            ] {
                if line.contains(raw) {
                    hits.push(format!("{rel}:{} {raw}", idx + 1));
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "use look::disclosure_body / eased_height / disclosure_chevron / Pressing::press: {hits:?}"
    );
}

/// The builders that draw a rounded box inside a padded or lined rounded frame, with the
/// expressions that may round their outer frame and the small marks in them that are not
/// boxes in the frame (a dot, a caret), each written as its builder chain from `el()` / `row()`
/// / `col()` to its radius, without white space. Every other `.radius(` / `.radius_corners(` in
/// them is an inner box: it is `0.0` (square, under the frame's clip, which core keeps
/// concentric), a name bound to an `Inset`'s radius, or the `.radius` of an `Inset`.
type Nesting = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);
const NESTING_BUILDERS: &[Nesting] = &[
    ("src/segment_track.rs", &["track_r"], &[]),
    ("src/toggle.rs", &["nest.outer()"], &[]),
    ("src/button.rs", &["self.size.radius(t)"], &[]),
    ("src/split_button.rs", &["self.size.radius(t)"], &[]),
    ("src/action_bar.rs", &["nest.outer()"], &[]),
    ("src/menubar.rs", &["nest.outer()"], &[]),
    ("src/toolbar.rs", &["nest.outer()"], &[]),
    ("src/status_bar.rs", &["nest.outer()"], &[]),
    ("src/input_shell.rs", &["nest.outer()"], &[]),
    ("src/tag_input.rs", &[], &[]),
    ("src/composer.rs", &["nest.outer()"], &[]),
    (
        "src/dock.rs",
        &["dock_r"],
        // The dot under an open app.
        &["el().size(dot,dot).radius(t.radii.pill)"],
    ),
    (
        "src/tabs.rs",
        // A tab's head, on the strip, which has no frame of its own.
        &["t.radii.small"],
        // The underline under the chosen tab.
        &["el().key(format!(\"{name}:bar\")).radius(t.radii.pill)"],
    ),
];

/// The calls that make an [`Inset`](weft_kit::foundations::Inset).
const INSET_CALLS: [&str; 3] = ["Inset::of(", "Inset::around(", "Inset::at("];

/// The names bound to an [`Inset`](weft_kit::foundations::Inset) in `code`
/// (`let nest = Inset::of(t);`), whose `.radius` is the radius of what the frame holds.
fn inset_names(code: &str) -> Vec<&str> {
    INSET_CALLS
        .iter()
        .flat_map(|call| code.match_indices(call).map(|(at, _)| at))
        .filter_map(|at| let_name(code, at))
        .collect()
}

/// The builder chain in `code` that ends with the radius call at `at` taking `arg`: from the
/// last `el()`, `row()` or `col()` before it, without white space.
fn radius_chain(code: &str, at: usize, call: &str, arg: &str) -> String {
    let from = ["el()", "row()", "col()"]
        .iter()
        .filter_map(|opener| code[..at].rfind(opener))
        .max()
        .unwrap_or(at);
    format!("{}{call}{arg})", &code[from..at])
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The name a `let` binds where `rhs` starts: `let [mut] name = ` just before `rhs_at`.
fn let_name(code: &str, rhs_at: usize) -> Option<&str> {
    let before = code[..rhs_at].trim_end().strip_suffix('=')?.trim_end();
    let name_start = before
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(0, |i| i + 1);
    let name = &before[name_start..];
    let head = before[..name_start].trim_end();
    let head = head.strip_suffix("mut").map_or(head, str::trim_end);
    (!name.is_empty() && head.ends_with("let")).then_some(name)
}

/// The places `word` is in `s` as a whole word.
fn word_at<'a>(s: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    s.match_indices(word).map(|(i, _)| i).filter(move |&i| {
        let ok = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        ok(s[..i].chars().next_back()) && ok(s[i + word.len()..].chars().next())
    })
}

/// `s` with every whole-word `word` blanked out.
fn blank_word(s: &str, word: &str) -> String {
    let mut out = s.to_string();
    for i in word_at(s, word).collect::<Vec<_>>() {
        out.replace_range(i..i + word.len(), &" ".repeat(word.len()));
    }
    out
}

/// Whether `rest`, what follows a radius, takes something off it (`- 1.0`, not `->`).
fn subtracts(rest: &str) -> bool {
    let rest = rest.trim_start();
    rest.starts_with('-') && !rest.starts_with("->")
}

/// The radius of an inner box worked out by hand from an outer one (`t.radii.medium - 1.0`,
/// `self.size.radius(t) - line`, or `let r = t.radii.medium;` and later `r - 1.0`) instead of
/// through `Inset`.
fn hand_nested_radius(code: &str) -> Vec<usize> {
    let mut hits = Vec::new();
    let mut aliases = Vec::new();
    for token in ["radii.", "radius(t)"] {
        for (at, _) in code.match_indices(token) {
            let mut rest = &code[at + token.len()..];
            if token == "radii." {
                rest = rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
            }
            if subtracts(rest) {
                hits.push(code[..at].lines().count());
            }
            // A name bound to the radius alone: `let r = t.radii.medium;`.
            let start = code[..at]
                .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
                .map_or(0, |i| i + 1);
            if rest.trim_start().starts_with(';')
                && let Some(name) = let_name(code, start)
            {
                aliases.push(name);
            }
        }
    }
    for name in aliases {
        for at in word_at(code, name) {
            if subtracts(&code[at + name.len()..]) {
                hits.push(code[..at].lines().count());
            }
        }
    }
    hits
}

#[test]
fn nested_boxes_take_their_radius_from_the_inset_rule() {
    use std::path::Path;

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect_rs_files(&manifest.join("src"), &mut files);
    collect_rs_files(&manifest.join("gallery"), &mut files);
    let mut by_hand = Vec::new();
    for path in &files {
        let rel = path.strip_prefix(manifest).unwrap().to_string_lossy();
        let code = strip_comments_and_tests(&std::fs::read_to_string(path).unwrap());
        for line in hand_nested_radius(&code) {
            by_hand.push(format!("{rel}:{line}"));
        }
    }
    assert!(
        by_hand.is_empty(),
        "an inner radius worked out from an outer one by hand; use foundations::Inset \
         (Inset::of(t), whose outer() rounds the frame): {by_hand:?}"
    );

    let mut loose = Vec::new();
    for &(rel, outer, marks) in NESTING_BUILDERS {
        let code = strip_comments_and_tests(&std::fs::read_to_string(manifest.join(rel)).unwrap());
        let insets = inset_names(&code);
        // A frame that holds the kit's one inset takes its corners from what it holds
        // (`nest.outer()`), never from a theme radius the inset would be cut from.
        let one_inset = code.contains("Inset::of(") || code.contains("Inset::around(");
        for frame in outer {
            assert!(
                code.contains(&format!(".radius({frame})")),
                "{rel} no longer rounds a frame with {frame}; update NESTING_BUILDERS"
            );
            assert!(
                !(one_inset && frame.contains("radii.")),
                "{rel} rounds a frame that holds Inset::of by {frame}; round it by the inset's \
                 outer() (outer radius = inner radius + gap)"
            );
        }
        let mut seen = Vec::new();
        for call in [".radius(", ".radius_corners("] {
            for (at, _) in code.match_indices(call) {
                let arg = extract_balanced_call_arg(&code, at + call.len() - 1)
                    .unwrap_or_default()
                    .trim();
                let by_rule = insets.iter().any(|n| arg == format!("{n}.radius"));
                if by_rule || arg.contains("Inset::") || outer.contains(&arg) {
                    continue;
                }
                let chain = radius_chain(&code, at, call, arg);
                if marks.contains(&chain.as_str()) {
                    seen.push(chain);
                    continue;
                }
                let mut rest = blank_word(arg, "0.0");
                for name in &insets {
                    rest = blank_word(&rest, name);
                }
                if rest.contains(|c: char| c.is_ascii_digit())
                    || rest.contains("radii")
                    || rest.contains("radius")
                {
                    loose.push(format!(
                        "{rel}:{} .radius({arg})",
                        code[..at].lines().count()
                    ));
                }
            }
        }
        for mark in marks {
            assert!(
                seen.iter().any(|s| s == mark),
                "{rel} no longer draws the mark {mark}; update NESTING_BUILDERS"
            );
        }
    }
    assert!(
        loose.is_empty(),
        "a box inside a rounded frame must be concentric with it: take the radius of \
         foundations::Inset (Inset::of(t).radius, the frame rounded by its outer()), or stay \
         square under the frame's clip: {loose:?}"
    );
}

#[test]
fn the_static_nesting_scan_catches_the_old_mistakes() {
    // Group B's starting point: the joined button and the OTP cell, worked out by hand.
    assert_eq!(
        hand_nested_radius("let r = (self.size.radius(t) - 1.0).max(0.0);").len(),
        1
    );
    assert_eq!(
        hand_nested_radius("let r_inner = (t.radii.medium - 1.0).max(0.0);").len(),
        1
    );
    assert!(hand_nested_radius("fn radius(t: &Theme) -> f32 { t.radii.small }").is_empty());
    assert_eq!(
        inset_names("let cell_r = Inset::at(track_r, pad + 1.0).radius;"),
        ["cell_r"]
    );
    assert!(word_at("[r, 0.0]", "r").next().is_some() && word_at("track_r", "r").next().is_none());
    // A name bound to the radius, taken from later.
    assert_eq!(
        hand_nested_radius("let r = t.radii.medium;\nlet inner = (r - 1.0).max(0.0);"),
        [2]
    );
    assert!(hand_nested_radius("let r = t.radii.medium;\nlet x = w - r;").is_empty());
    // A bound name is blanked only where it is a whole word.
    assert_eq!(blank_word("[r, cell_r]", "r"), "[ , cell_r]");
    assert_eq!(inset_names("let mut nest = Inset::of(t);"), ["nest"]);
}

/// The corner radius drawn for the box at `rect` (its fill, or its line when it has no fill).
fn drawn_radius(cmds: &[weft_gfx::Cmd], rect: weft::Rect) -> Option<f32> {
    let near = |r: &weft::Rect| {
        (r.x - rect.x).abs() < 0.5
            && (r.y - rect.y).abs() < 0.5
            && (r.w - rect.w).abs() < 0.5
            && (r.h - rect.h).abs() < 0.5
    };
    cmds.iter().find_map(|c| match c {
        weft_gfx::Cmd::Rect { rect: r, radii, .. }
        | weft_gfx::Cmd::Border { rect: r, radii, .. }
            if near(r) =>
        {
            Some(radii.tl)
        }
        _ => None,
    })
}

/// A side of a frame that a nested element is near.
#[derive(Clone, Copy, Debug)]
enum Side {
    Top,
    Bottom,
    Start,
    End,
}

/// What a case of the nesting test holds the nested element to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Nest {
    /// The kit's one inset: [`Inset::GAP`](weft_kit::foundations::Inset::GAP) on every side it
    /// is near, and the frame's radius its radius plus the gap.
    One,
    /// The one inset around a box that draws nothing (a chevron's): the gaps only.
    Bare,
    /// A frame whose radius something else fixes (a split button's halves inside its line): one
    /// gap on every side, the frame's radius its radius plus it.
    Fixed,
}

/// Every button, pill or cell nested in a framed container sits the kit's one inset
/// (`Inset::GAP`) in from the frame on each side it is near (top, bottom, start, end), the same
/// in every component, and the frame's corners are its corners plus that gap, so the two curves
/// share a centre and the inner one keeps a real radius: measured on what is drawn.
#[test]
fn nested_controls_sit_at_one_inset_with_concentric_corners() {
    use Side::{Bottom, End, Start, Top};
    use weft::row;
    use weft_kit::foundations::Inset;
    use weft_kit::{
        ActionBar, ActionBarItem, Breadcrumb, Button, ButtonSize, ButtonVariant, ColorInput,
        Combobox, Composer, DateField, DateValue, Dock, DockItem, InputShell, InputSize,
        MenuOption, Menubar, MenubarMenu, MultiSelect, MultiSelectLabels, MultiSelectOption,
        NumberInput, SearchBar, Segment, SegmentTrack, Select, SplitButton, Spoiler, StatusBar,
        StatusBarItem, TagInput, TimeField, TimeValue, Toolbar, ToolbarItem,
    };

    fn view(size: &InputSize, cx: &Cx) -> El<InputSize> {
        let size = *size;
        let bsize = match size {
            InputSize::Small => ButtonSize::Small,
            InputSize::Medium => ButtonSize::Medium,
            InputSize::Large => ButtonSize::Large,
        };
        let line = |child: El<InputSize>| row().child(child);
        col()
            .gap(16.0)
            .pad(16.0)
            .w(560.0)
            .child(line(
                InputShell::new()
                    .size(size)
                    .key("shell")
                    .child(text("weft.dev/").grow(1.0))
                    .trailing(
                        Button::new("shell:go", "Shorten")
                            .variant(ButtonVariant::Secondary)
                            .size(size.action())
                            .build(cx),
                    )
                    .build(cx)
                    .w(320.0),
            ))
            .child(
                TextInput::new("ti", "Name", "weft")
                    .size(size)
                    .clearable(true)
                    .on_change(|_, _, _| {})
                    .build(cx),
            )
            .child(line(
                Button::new("btn", "Save")
                    .variant(ButtonVariant::Secondary)
                    .size(bsize)
                    .build(cx),
            ))
            .child(
                SearchBar::new("srch", "Find", "weft")
                    .on_change(|_, _, _| {})
                    .on_next(|_, _| {})
                    .build(cx),
            )
            .child(line(
                NumberInput::new("num", "Count")
                    .size(size)
                    .steppers("Less", "More")
                    .build(cx)
                    .w(200.0),
            ))
            .child(line(
                ColorInput::new(
                    "col",
                    "Colour",
                    Hsv::from_color(Color::rgba8(59, 130, 246, 255)),
                )
                .build(cx)
                .w(260.0),
            ))
            .child(line(
                TagInput::new("tags", "Tags", ["rust"], "")
                    .on_remove(|_, _, _| {})
                    .build(cx)
                    .w(260.0),
            ))
            .child(line(
                Select::new("sel", "Region")
                    .option("North")
                    .build(cx)
                    .w(220.0),
            ))
            .child(line(
                Combobox::new("cb", "City", ["Oslo", "Lima"], "None")
                    .build(cx)
                    .w(220.0),
            ))
            .child(line(
                SegmentTrack::new("track", "View")
                    .selected(Some(0))
                    .segment(Segment::new("List"))
                    .segment(Segment::new("Grid"))
                    .build(cx),
            ))
            .child(line(
                Menubar::new(
                    "mb",
                    [
                        MenubarMenu::new("File", vec![MenuOption::new("New")]),
                        MenubarMenu::new("Edit", vec![MenuOption::new("Undo")]),
                    ],
                )
                .build(cx),
            ))
            .child(line(
                Toolbar::new(
                    "tb",
                    "Format",
                    [
                        ToolbarItem::button("tb:bold", "Bold").on_press(|_, _| {}),
                        ToolbarItem::button("tb:italic", "Italic").on_press(|_, _| {}),
                    ],
                )
                .bordered(true)
                .build(cx),
            ))
            .child(
                StatusBar::new()
                    .key("sb")
                    .leading(
                        StatusBarItem::new("main")
                            .key("sb-branch")
                            .icon(Builtin::Zap)
                            .on_press(|_, _| {}),
                    )
                    .build(cx),
            )
            .child(line(
                Dock::new(
                    "dock",
                    [
                        DockItem::app("a", "Files", Builtin::Folder),
                        DockItem::app("b", "Mail", Builtin::Mail),
                    ],
                )
                .build(cx),
            ))
            .child(line(
                ActionBar::new("bar", 3)
                    .action(ActionBarItem::new("archive", "Archive"))
                    .on_clear(|_, _| {})
                    .build(cx),
            ))
            .child(
                Composer::new("comp", "Message", "Send")
                    .text("hi")
                    .on_send(|_, _, _| {})
                    .build(cx),
            )
            .child(line(
                SplitButton::new("split", "Merge")
                    .variant(ButtonVariant::Outline)
                    .open(true)
                    .on_open(|_, _| {})
                    .items(vec![MenuOption::new("Squash"), MenuOption::new("Rebase")])
                    .build(cx),
            ))
            .child(
                ButtonGroup::new("joined", "Actions")
                    .size(bsize)
                    .button(cx, "joined:1", "One", None, |_, _| {})
                    .button(cx, "joined:2", "Two", None, |_, _| {})
                    .build(cx),
            )
            .child(
                ButtonGroup::new("icons", "Zoom")
                    .size(bsize)
                    .icon_button(cx, "icons:out", "Out", Builtin::ZoomOut, |_, _| {})
                    .icon_button(cx, "icons:in", "In", Builtin::ZoomIn, |_, _| {})
                    .build(cx),
            )
            .child(
                ToggleGroup::new("tg", "Align", ["l"])
                    .item(ToggleGroupItem::new("l", "Left"))
                    .item(ToggleGroupItem::new("r", "Right"))
                    .on_toggle(|_, _, _| {})
                    .build(cx),
            )
            .child(line(
                MultiSelect::new(
                    "ms",
                    MultiSelectLabels {
                        name: "Tags".into(),
                        ..MultiSelectLabels::default()
                    },
                    [MultiSelectOption::new("rust", "Rust")],
                    ["rust"],
                )
                .on_change(|_, _, _| {})
                .build(cx)
                .w(260.0),
            ))
            .child(line(
                DateField::new("df", "Date", DateValue::new(2026, 3, 14)).build(cx),
            ))
            .child(line(
                TimeField::new("tf", "Time", TimeValue::new(9, 30, 0)).build(cx),
            ))
            .child(line(
                Spoiler::new("spoil", "API key", "sk-123", false).build(cx),
            ))
            .child(line(
                Breadcrumb::new("crumbs", "Path", ["Home", "Docs", "Inset"]).build(cx),
            ))
    }
    // Every corner preset at every density, a theme with no rounding at all, and every field
    // size.
    let mut square = Theme::light();
    square.radii.small = 0.0;
    square.radii.medium = 0.0;
    square.radii.large = 0.0;
    let mut configs = vec![("square".to_string(), square, InputSize::Medium)];
    for corners in [CornerStyle::Sharp, CornerStyle::Soft, CornerStyle::Round] {
        for density in [Density::Compact, Density::Default, Density::Comfortable] {
            configs.push((
                format!("{corners:?} {density:?}"),
                Theme::light().with_corners(corners).with_density(density),
                InputSize::Medium,
            ));
        }
    }
    for size in [InputSize::Small, InputSize::Large] {
        configs.push((format!("{size:?} fields"), Theme::light(), size));
    }
    for (config, theme, size) in configs {
        let round = theme.radii.small > 0.0;
        let mut rt = Runtime::new(size, view, (640.0, 2200.0), 1.0, false);
        rt.set_theme(theme);
        rt.frame();

        // (name, frame, nested element, the sides of the frame it is near, what it is held to)
        let cases: &[(&str, &str, &str, &[Side], Nest)] = &[
            (
                "InputShell button",
                "shell",
                "shell:go",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "TextInput clear",
                "ti",
                "ti:clear",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "SearchBar next",
                "srch",
                "srch:next",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "NumberInput step",
                "num",
                "num:inc",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "NumberInput step",
                "num",
                "num:dec",
                &[Top, Bottom],
                Nest::One,
            ),
            (
                "ColorInput format",
                "col:shell",
                "col:fmt",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "ColorInput swatch",
                "col:shell",
                "col:swatch",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "TagInput tag",
                "tags",
                "tags:tag:0",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "Select chevron",
                "sel",
                "sel:chevron",
                &[Top, Bottom, End],
                Nest::Bare,
            ),
            (
                "Combobox chevron",
                "cb",
                "cb:chevron",
                &[Top, Bottom, End],
                Nest::Bare,
            ),
            (
                "SegmentTrack pill",
                "track",
                "track:pill:0",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "Menubar menu",
                "mb",
                "mb:m:0",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "Toolbar button",
                "tb",
                "tb:bold",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "StatusBar item",
                "sb",
                "sb-branch",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "Dock tile",
                "dock",
                "dock:a",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "ActionBar clear",
                "bar",
                "bar:clear",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "ActionBar action",
                "bar",
                "bar:act:archive",
                &[Top, Bottom],
                Nest::One,
            ),
            (
                "Composer send",
                "comp",
                "comp:send",
                &[Bottom, End],
                Nest::One,
            ),
            (
                "ButtonGroup button",
                "joined",
                "joined:1",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "ButtonGroup icon button",
                "icons",
                "icons:in",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "ToggleGroup item",
                "tg",
                "tg:l",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "SplitButton half",
                "split:group",
                "split",
                &[Top, Bottom, Start],
                Nest::Fixed,
            ),
            (
                "SplitButton menu row",
                "split:menu",
                "split:menu:0",
                &[Top, Start, End],
                Nest::One,
            ),
            (
                "MultiSelect chip",
                "ms:trigger",
                "ms:chip:rust",
                &[Top, Bottom, Start],
                Nest::One,
            ),
            (
                "MultiSelect chevron",
                "ms:trigger",
                "ms:trigger:chevron",
                &[Top, Bottom, End],
                Nest::Bare,
            ),
            (
                "DateField day",
                "df",
                "df:seg:2",
                &[Top, Bottom, End],
                Nest::One,
            ),
            (
                "DateField year",
                "df",
                "df:seg:0",
                &[Top, Bottom],
                Nest::One,
            ),
            (
                "TimeField minute",
                "tf",
                "tf:mm",
                &[Top, Bottom, End],
                Nest::One,
            ),
        ];
        for &(name, outer_key, inner_key, sides, nest) in cases {
            let outer = rt
                .rect_of(outer_key)
                .unwrap_or_else(|| panic!("{config}, {name}: {outer_key} laid out"));
            let inner = rt
                .rect_of(inner_key)
                .unwrap_or_else(|| panic!("{config}, {name}: {inner_key} laid out"));
            // Under the pointer, a quiet element draws its box too.
            rt.pointer_move(inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
            for _ in 0..240 {
                if !rt.is_animating() {
                    break;
                }
                rt.advance(1.0 / 60.0);
            }
            let cmds = rt.frame().cmds.clone();
            let gap_of = |side: Side| match side {
                Top => inner.y - outer.y,
                Bottom => outer.y + outer.h - inner.y - inner.h,
                Start => inner.x - outer.x,
                End => outer.x + outer.w - inner.x - inner.w,
            };
            let gap = gap_of(sides[0]);
            for &side in sides {
                assert!(
                    (gap_of(side) - gap).abs() < 0.5,
                    "{config}, {name}: {side:?} gap {} is not the {:?} gap {gap} ({inner_key} in {outer_key})",
                    gap_of(side),
                    sides[0]
                );
            }
            if nest != Nest::Fixed {
                assert!(
                    (gap - Inset::GAP).abs() < 0.5,
                    "{config}, {name}: gap {gap} is not the kit's one inset {}",
                    Inset::GAP
                );
            }
            if nest == Nest::Bare {
                continue;
            }
            let outer_r = drawn_radius(&cmds, outer)
                .unwrap_or_else(|| panic!("{config}, {name}: the frame {outer_key} is drawn"));
            let inner_r = drawn_radius(&cmds, inner)
                .unwrap_or_else(|| panic!("{config}, {name}: the box of {inner_key} is drawn"));
            // A square box sits in a square frame; a round one in a frame its radius plus the gap.
            let want = if inner_r > 0.0 { inner_r + gap } else { 0.0 };
            assert!(
                (outer_r - want).abs() < 0.5,
                "{config}, {name}: the frame's radius {outer_r} is not {want}, the radius \
             {inner_r} plus the gap {gap}"
            );
            assert!(
                !round || inner_r >= 2.0,
                "{config}, {name}: radius {inner_r} is too square to sit in a round frame"
            );
        }

        // A button on its own as high as a field rounds like the field.
        let cmds = rt.frame().cmds.clone();
        let field_r = drawn_radius(&cmds, rt.rect_of("ti").unwrap()).expect("the field is drawn");
        let button_r =
            drawn_radius(&cmds, rt.rect_of("btn").unwrap()).expect("the button is drawn");
        assert!(
            (field_r - button_r).abs() < 0.5,
            "{config}: a button rounds at {button_r} beside a field of its height at {field_r}"
        );
        assert!(
            round || field_r == 0.0,
            "{config}: a theme with no rounding draws a field at {field_r}"
        );

        // Buttons after one another in a field or a bar sit as far apart as from the frame's line,
        // so the room round each is the same on every side.
        for (name, first, second) in [
            ("NumberInput steppers", "num:dec", "num:inc"),
            ("Toolbar buttons", "tb:bold", "tb:italic"),
            ("Menubar menus", "mb:m:0", "mb:m:1"),
        ] {
            let a = rt.rect_of(first).expect("first laid out");
            let b = rt.rect_of(second).expect("second laid out");
            let apart = b.x - (a.x + a.w);
            assert!(
                (apart - (Inset::GAP - 1.0)).abs() < 0.5,
                "{config}, {name}: {apart} apart, not the {} of room inside the frame's line",
                Inset::GAP - 1.0
            );
        }

        // Icon buttons of a group are square.
        for key in ["icons:out", "icons:in"] {
            let icon = rt.rect_of(key).expect("the icon button is laid out");
            assert!(
                (icon.w - icon.h).abs() < 0.5,
                "{config}: ButtonGroup icon button {key} {icon:?} is not square"
            );
        }
    }

    let mut rt = Runtime::new(InputSize::Medium, view, (640.0, 2200.0), 1.0, false);
    rt.frame();

    // MultiSelect's chevron is level with its chips.
    let chip = rt.rect_of("ms:chip:rust").unwrap();
    let chevron = rt.rect_of("ms:trigger:chevron").unwrap();
    assert!(
        (chip.y + chip.h / 2.0 - chevron.y - chevron.h / 2.0).abs() < 0.5,
        "MultiSelect: the chevron {chevron:?} is not level with the chips {chip:?}"
    );

    // In a tag too square for a concentric box (TagInput's, MultiSelect's), the remove button
    // sits at the tag's inset and draws no box, even under the pointer: its × darkens instead.
    for (name, tag, remove) in [
        ("TagInput", "tags:tag:0", "tags:tag:0:remove"),
        ("MultiSelect", "ms:chip:rust", "ms:chip:rust:remove"),
    ] {
        let outer = rt
            .rect_of(tag)
            .unwrap_or_else(|| panic!("{name}: {tag} laid out"));
        let inner = rt
            .rect_of(remove)
            .unwrap_or_else(|| panic!("{name}: {remove} laid out"));
        rt.pointer_move(inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
        for _ in 0..240 {
            if !rt.is_animating() {
                break;
            }
            rt.advance(1.0 / 60.0);
        }
        let cmds = rt.frame().cmds.clone();
        let (top, bottom) = (inner.y - outer.y, outer.y + outer.h - inner.y - inner.h);
        let end = outer.x + outer.w - inner.x - inner.w;
        assert!(
            (top - bottom).abs() < 0.5 && (top - end).abs() < 0.5,
            "{name} remove: gaps top {top}, bottom {bottom}, end {end} are not one inset"
        );
        assert!(
            drawn_radius(&cmds, inner).is_none(),
            "{name} remove: draws a box in a tag too square to hold one concentrically"
        );
    }

    // The masked Spoiler's dots sit on the middle of the line, level with its eye.
    let eye = rt.rect_of("spoil:eye").expect("the eye is laid out");
    let mask = rt.rect_of("spoil:mask").expect("the mask is laid out");
    let mid = |r: weft::Rect| r.y + r.h / 2.0;
    assert!(
        (mid(eye) - mid(mask)).abs() < 0.5,
        "Spoiler: the dots' middle {} is not the eye's {}",
        mid(mask),
        mid(eye)
    );

    // A crumb carries its padding at rest; the first one's spills into the gutter, so its
    // words start where the path does, and every crumb is as high as the current one.
    let path = rt.rect_of("crumbs").expect("the path is laid out");
    let first = rt.rect_of("crumbs:0").expect("the first crumb is laid out");
    let last = rt
        .rect_of("crumbs:2")
        .expect("the current crumb is laid out");
    assert!(
        (first.x + 8.0 - path.x).abs() < 0.5,
        "Breadcrumb: the first crumb's words start at {}, not at the path's start {}",
        first.x + 8.0,
        path.x
    );
    assert!(
        (first.h - last.h).abs() < 0.5 && (mid(first) - mid(last)).abs() < 0.5,
        "Breadcrumb: a link crumb {first:?} is not level with the current one {last:?}"
    );
}

/// A switch's knob sits the same gap from the track's edge on every side, off and on, at
/// every size.
#[test]
fn a_switch_knob_keeps_one_gap_on_and_off_at_every_size() {
    use weft::row;
    use weft_kit::{Switch, SwitchSize};

    const SIZES: [SwitchSize; 3] = [SwitchSize::Small, SwitchSize::Medium, SwitchSize::Large];
    fn view(_: &(), cx: &Cx) -> El<()> {
        let mut out = col().gap(12.0).pad(12.0);
        for (i, size) in SIZES.into_iter().enumerate() {
            let mut line = row().gap(12.0);
            for on in [false, true] {
                line = line.child(
                    Switch::new(format!("sw:{i}:{on}"), "Wi-Fi")
                        .size(size)
                        .on(on)
                        .hide_label()
                        .build(cx),
                );
            }
            out = out.child(line);
        }
        out
    }
    let mut rt = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    rt.frame();
    for _ in 0..240 {
        if !rt.is_animating() {
            break;
        }
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    let mut gaps = Vec::new();
    for i in 0..SIZES.len() {
        for on in [false, true] {
            let track = rt.rect_of(&format!("sw:{i}:{on}")).expect("the track");
            let knob = rt.rect_of(&format!("sw:{i}:{on}:knob")).expect("the knob");
            let top = knob.y - track.y;
            let bottom = track.y + track.h - knob.y - knob.h;
            let side = if on {
                track.x + track.w - knob.x - knob.w
            } else {
                knob.x - track.x
            };
            for g in [top, bottom, side] {
                assert!(
                    (g - top).abs() < 0.5,
                    "switch {i} on={on}: gaps top {top}, bottom {bottom}, side {side} differ"
                );
            }
            gaps.push(top);
        }
    }
    assert!(
        gaps.iter().all(|g| (g - gaps[0]).abs() < 0.5),
        "the knob's gap differs across sizes and states: {gaps:?}"
    );
}

/// A switch's knob is the same colour on and off on every coloured accent, light and dark, so
/// the gap round it reads the same in both states; only on a track of its own colour does it
/// take the accent's ink, and then it still stands out.
#[test]
fn a_switch_knob_keeps_its_colour_on_every_accent() {
    use weft::row;
    use weft_gfx::{Cmd, Paint};
    use weft_kit::{AccentColor, Switch};

    fn view(_: &(), cx: &Cx) -> El<()> {
        row()
            .gap(12.0)
            .pad(12.0)
            .child(Switch::new("off", "Off").hide_label().build(cx))
            .child(Switch::new("on", "On").on(true).hide_label().build(cx))
    }
    let fill_of = |cmds: &[Cmd], rect: weft::Rect| {
        cmds.iter()
            .rev()
            .find_map(|c| match c {
                Cmd::Rect {
                    rect: r,
                    paint: Paint::Solid(col),
                    ..
                } if (r.x - rect.x).abs() < 0.5
                    && (r.y - rect.y).abs() < 0.5
                    && (r.w - rect.w).abs() < 0.5
                    && (r.h - rect.h).abs() < 0.5 =>
                {
                    Some(*col)
                }
                _ => None,
            })
            .expect("the knob is drawn")
    };
    for base in [
        Theme::light(),
        Theme::dark(),
        Theme::classic_light(),
        Theme::classic_dark(),
        Theme::penta_light(),
        Theme::penta_dark(),
    ] {
        for accent in AccentColor::ALL {
            let theme = match accent.color(base.scheme) {
                Some(color) => base.clone().with_accent(color),
                None => base.clone(),
            };
            let track = theme.colors.accent;
            let mut rt = Runtime::new((), view, (200.0, 80.0), 1.0, false);
            rt.set_theme(theme);
            rt.frame();
            for _ in 0..240 {
                if !rt.is_animating() {
                    break;
                }
                rt.advance(1.0 / 60.0);
            }
            let cmds = rt.frame().cmds.clone();
            let off = fill_of(&cmds, rt.rect_of("off:knob").unwrap());
            let on = fill_of(&cmds, rt.rect_of("on:knob").unwrap());
            let name = accent.name();
            if accent.color(base.scheme).is_some() {
                assert_eq!(
                    on, off,
                    "{name} accent ({:?}): the knob turns {on:?} on, {off:?} off",
                    base.scheme
                );
            }
            assert!(
                on.contrast(track) >= 1.25,
                "{name} accent ({:?}): the knob {on:?} vanishes into the track {track:?}",
                base.scheme
            );
        }
    }
}

/// Names of other design systems, docs sites and design guides, compacted (see
/// [`compact_words`]) and reversed, so that this file does not spell them either. `true` marks a
/// name that counts only as a whole word; the others count wherever a word starts.
const BANNED_NAMES_REVERSED: &[(&str, bool)] = &[
    ("iuecno", false),
    ("scodecno", false),
    ("ncdahs", false),
    ("iuxidar", false),
    ("semehtxidar", false),
    ("sevitimirpxidar", false),
    ("ssctdniwliat", false),
    ("ssalcdniwliat", false),
    ("iuarkahc", false),
    ("iulairetam", false),
    ("ngisedlairetam", false),
    ("ngisedtna", false),
    ("dtna", true),
    ("ium", true),
    ("lecrev", false),
    ("enitnam", false),
    ("iuysiad", false),
    ("iusseldaeh", false),
    ("iutneulf", false),
    ("ngisednobrac", false),
    ("iugnirotcafer", false),
    ("llikseltsat", false),
    ("senilediugecafretninamuh", false),
    ("llikskramllah", false),
    ("vkramllah", false),
    ("kramllah/slliks", false),
];

/// Whether `c` only joins the parts of a name: white space (tab and no-break space included),
/// `-`, `_` and the Unicode hyphens and dashes.
fn is_name_separator(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '-' | '_' | '\u{2010}'
                ..='\u{2015}' | '\u{2043}' | '\u{2212}' | '\u{fe58}' | '\u{fe63}' | '\u{ff0d}'
        )
}

/// A line read for names: see [`compact_words`].
struct Words {
    compact: String,
    /// Byte offsets in `compact` where a word starts.
    starts: Vec<usize>,
    /// Where a whole word starts and ends: as `starts`, but `_` joins words (`ABC_NAME` is one).
    whole_starts: Vec<usize>,
    whole_ends: Vec<usize>,
}

/// `text` in lower case without separators ([`is_name_separator`], and `.` inside a URL-like
/// token, one holding `://` or `www.`), with the byte offsets where words start and end. A
/// word starts after a character that is not a letter or digit and at a lower-to-upper case
/// step (`fooBar`), and ends before one.
fn compact_words(text: &str) -> Words {
    let mut w = Words {
        compact: String::new(),
        starts: Vec::new(),
        whole_starts: Vec::new(),
        whole_ends: Vec::new(),
    };
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    for token in text.split(char::is_whitespace) {
        let url = token.contains("://") || token.contains("www.");
        let mut prev: Option<char> = None;
        for c in token.chars() {
            let skip = is_name_separator(c) || (url && c == '.');
            let camel = prev.is_some_and(char::is_lowercase) && c.is_uppercase();
            let prev_word = prev.is_some_and(char::is_alphanumeric);
            let prev_ident = prev.is_some_and(ident);
            if prev_word && (!ident(c) || camel) {
                w.whole_ends.push(w.compact.len());
            }
            if !skip {
                if c.is_alphanumeric() {
                    if !prev_word || camel {
                        w.starts.push(w.compact.len());
                    }
                    if !prev_ident || camel {
                        w.whole_starts.push(w.compact.len());
                    }
                }
                w.compact.extend(c.to_lowercase());
            }
            prev = Some(c);
        }
        if prev.is_some_and(char::is_alphanumeric) {
            w.whole_ends.push(w.compact.len());
        }
    }
    w
}

/// The banned names in `text` ([`BANNED_NAMES_REVERSED`]).
fn names_in(text: &str) -> Vec<&'static str> {
    static NAMES: std::sync::LazyLock<Vec<(String, bool)>> = std::sync::LazyLock::new(|| {
        BANNED_NAMES_REVERSED
            .iter()
            .map(|&(reversed, whole)| (reversed.chars().rev().collect(), whole))
            .collect()
    });
    let w = compact_words(text);
    NAMES
        .iter()
        .filter(|(name, whole)| {
            w.compact.match_indices(name.as_str()).any(|(at, _)| {
                if *whole {
                    w.whole_starts.contains(&at) && w.whole_ends.contains(&(at + name.len()))
                } else {
                    w.starts.contains(&at)
                }
            })
        })
        .map(|(name, _)| name.as_str())
        .collect()
}

/// The `(line, name)` of each banned name in `text`, on one line or split over two (the second
/// read without its comment marker).
fn banned_names(text: &str) -> Vec<(usize, &'static str)> {
    let lines: Vec<&str> = text.lines().collect();
    let per_line: Vec<Vec<&str>> = lines.iter().map(|l| names_in(l)).collect();
    let mut hits = Vec::new();
    for (i, names) in per_line.iter().enumerate() {
        hits.extend(names.iter().map(|&n| (i + 1, n)));
        let Some(next) = lines.get(i + 1) else {
            continue;
        };
        let next = next
            .trim_start()
            .trim_start_matches(['/', '#', '*', '!', '>'])
            .trim_start();
        for name in names_in(&format!("{} {next}", lines[i])) {
            if !names.contains(&name) && !per_line[i + 1].contains(&name) {
                hits.push((i + 1, name));
            }
        }
    }
    hits
}

fn collect_text_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if !matches!(name, "target" | ".git" | "node_modules") {
                collect_text_files(&path, out);
            }
        } else if matches!(
            path.extension().and_then(|s| s.to_str()),
            Some(
                "rs" | "md"
                    | "weft"
                    | "toml"
                    | "tree"
                    | "txt"
                    | "sh"
                    | "py"
                    | "yml"
                    | "yaml"
                    | "json"
            )
        ) {
            out.push(path);
        }
    }
}

/// No other design system, docs site or design guide is named in any text file of the
/// workspace (sources, scripts, goldens, docs and CI files; `target`, `.git` and
/// `node_modules` aside). The payment and login brand marks and their NOTICE are the one
/// exception.
#[test]
fn no_third_party_brand_names() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.parent().expect("workspace root");
    let mut files = Vec::new();
    collect_text_files(root, &mut files);
    let exempt = manifest.join("src").join("brand_marks");
    let mut found = Vec::new();
    for file in files {
        if file.starts_with(&exempt) || file == exempt.with_extension("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&file).expect("read source");
        for (line, name) in banned_names(&text) {
            let rel = file.strip_prefix(root).unwrap_or(&file).display();
            found.push(format!("{rel}:{line}: {name}"));
        }
    }
    assert!(
        found.is_empty(),
        "third-party names in the sources; describe the component plainly:\n{}",
        found.join("\n")
    );
}

#[test]
fn ansi_terminal_mounts_virtualizes_scrollback_and_handles_interactions() {
    use weft::{KeyEvent, Point};
    use weft_kit::{
        AnsiTerminal, AnsiTerminalLabels, AnsiTerminalModel, CursorStyle, resolve_cell_colors,
        safe_open_url,
    };
    use weft_tsp::{AnsiColor, CellAttrs};

    struct S {
        term: AnsiTerminalModel,
        pty_bytes: Vec<u8>,
        copied_count: usize,
        last_link: Option<String>,
        preview_mode: bool,
    }

    fn labels() -> AnsiTerminalLabels {
        AnsiTerminalLabels {
            title: "Session".into(),
            copy: "Copy".into(),
            copied: "Copied".into(),
            expand: "Expand".into(),
            collapse: "Collapse".into(),
            jump_to_tail: "Tail".into(),
            output_list: "Output".into(),
        }
    }

    fn view(s: &S, cx: &Cx) -> El<S> {
        let mut t = AnsiTerminal::new("term", labels(), &s.term, |st: &mut S| &mut st.term)
            .height(180.0)
            .cursor_style(CursorStyle::Bar)
            .on_pty_input(|st: &mut S, _, bytes| st.pty_bytes.extend_from_slice(&bytes))
            .on_open_link(|st: &mut S, _, url| st.last_link = Some(url))
            .on_copy(|st: &mut S, _| st.copied_count += 1);
        if s.preview_mode {
            t = t.preview(3);
        }
        col().w(620.0).pad(12.0).child(t.build(cx))
    }

    let mut term = AnsiTerminalModel::new(80, 24);
    for i in 0..400 {
        term.feed_str(&format!("\x1b[32mline {i}\x1b[0m\r\n"));
    }
    assert!(term.populated_len() > 350);

    let mut rt = Runtime::new(
        S {
            term,
            pty_bytes: Vec::new(),
            copied_count: 0,
            last_link: None,
            preview_mode: true,
        },
        view,
        (680.0, 400.0),
        1.0,
        false,
    );
    rt.frame();

    // Preview collapsed -> expand button present and clickable.
    let exp_r = rt.rect_of("term:expand").expect("expand button rect");
    let c: Point = exp_r.center();
    rt.pointer_move(c.x, c.y);
    rt.pointer_down(c.x, c.y);
    rt.pointer_up(c.x, c.y);
    rt.frame();
    assert!(rt.state().term.is_expanded());

    // Virtualization check: 400+ rows exist, but far fewer row keys are laid out in the viewport.
    let built_rows = (0..400)
        .filter(|i| rt.rect_of(&format!("term:r:{i}")).is_some())
        .count();
    assert!(
        built_rows > 0 && built_rows < 80,
        "expected virtualized list to build only visible+overscan rows, built {built_rows}"
    );

    // Copy action populates clipboard and marks copied.
    let copy_r = rt.rect_of("term:copy").expect("copy button rect");
    rt.pointer_move(copy_r.center().x, copy_r.center().y);
    rt.pointer_down(copy_r.center().x, copy_r.center().y);
    rt.pointer_up(copy_r.center().x, copy_r.center().y);
    rt.frame();
    assert_eq!(rt.state().copied_count, 1);
    assert!(rt.state().term.is_copied());
    assert!(rt.clipboard().unwrap_or_default().contains("line 399"));

    // Keyboard input forwarding while terminal viewport is focused.
    rt.focus("term:viewport");
    rt.frame();
    rt.key_down(&KeyEvent::new("ArrowUp"));
    rt.key_down(&KeyEvent::new("Enter"));
    rt.frame();
    assert_eq!(rt.state().pty_bytes, b"\x1b[A\r");

    // Safe URL filtering & light/dark contrast invariant check.
    assert!(safe_open_url("https://weft.dev").is_some());
    assert!(safe_open_url("javascript:alert(1)").is_none());
    for theme in [Theme::light(), Theme::dark()] {
        let (fg, bg) = resolve_cell_colors(
            CellAttrs {
                fg: AnsiColor::Rgb(240, 240, 240),
                ..CellAttrs::default()
            },
            &theme,
            theme.colors.page,
        );
        assert!(fg.contrast(bg.unwrap_or(theme.colors.page)) >= 4.5);
    }
}

#[test]
fn genui_standard_and_chat_libraries_are_100_percent_bound() {
    use weft_kit::{chat_kit_library, is_bound_component, standard_kit_library};

    let std_lib = standard_kit_library();
    let chat_lib = chat_kit_library();
    assert!(std_lib.len() >= 60);
    assert!(chat_lib.len() >= 60);

    for schema in std_lib.components() {
        assert!(
            is_bound_component(&schema.name),
            "standard_kit_library component `{}` has no weft-kit binding",
            schema.name
        );
    }
    for schema in chat_lib.components() {
        assert!(
            is_bound_component(&schema.name),
            "chat_kit_library component `{}` has no weft-kit binding",
            schema.name
        );
    }

    // Explicitly verify all 6 read-only chart adapters (including Heatmap).
    for chart in [
        "BarChart",
        "LineChart",
        "PieChart",
        "RadarChart",
        "Heatmap",
        "Sparkline",
    ] {
        assert!(std_lib.contains(chart), "standard library missing {chart}");
        assert!(is_bound_component(chart), "kit binding missing {chart}");
    }
}

#[test]
fn shell_viz_mounts_toggles_layers_playback_and_inspector() {
    use weft_kit::{ShellViz, ShellVizLabels, ShellVizModel};
    use weft_tsp::{
        ShellState, ShellVizEffect, ShellVizLayers, ShellVizMode, ShellVizPresentation,
        ShellVizRow, ShellVizSegment, ShellVizWatch,
    };

    struct S {
        viz: ShellVizModel,
        selection_events: Vec<Option<usize>>,
    }

    fn labels() -> ShellVizLabels {
        ShellVizLabels {
            title: "Build".into(),
            mode_group: "Mode".into(),
            mode_raw: "Raw".into(),
            mode_pseudo: "Pseudo".into(),
            layers_group: "Layers".into(),
            layer_color: "Color".into(),
            layer_inline: "Inline".into(),
            layer_idioms: "Idioms".into(),
            layer_effects: "Effects".into(),
            layer_unwrap: "Unwrap".into(),
            play: "Play".into(),
            pause: "Pause".into(),
            step_back: "Prev".into(),
            step_forward: "Next".into(),
            reset: "Reset".into(),
            live: "Live".into(),
            scrubber: "Timeline".into(),
            speed_group: "Speed".into(),
            speeds: vec![(0.5, "0.5×".into()), (1.0, "1×".into()), (2.0, "2×".into())],
            rows_list: "Steps".into(),
            inspector_title: "Inspector".into(),
            inspector_command: "Command".into(),
            inspector_status: "Status".into(),
            inspector_watches: "Watches".into(),
            inspector_effects: "Effects".into(),
            inspector_output: "Output".into(),
            state_pending: "Pending".into(),
            state_running: "Running".into(),
            state_ok: "Ok".into(),
            state_fail: "Fail".into(),
            state_skipped: "Skipped".into(),
            expand: "More".into(),
            collapse: "Less".into(),
        }
    }

    let pres = ShellVizPresentation {
        title: Some("ci.sh".into()),
        mode: ShellVizMode::Raw,
        layers: ShellVizLayers::default(),
        rows: vec![
            ShellVizRow {
                id: "s1".into(),
                index: 0,
                raw: "cargo check".into(),
                pseudo: "Check workspace".into(),
                segments: vec![ShellVizSegment {
                    text: "cargo".into(),
                    kind: "cmd".into(),
                    color: None,
                    tooltip: None,
                }],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(0),
                completed_ms: Some(300),
                effects: vec![],
                watches: vec![ShellVizWatch {
                    name: "CRATES".into(),
                    value: "6".into(),
                    changed: true,
                }],
                output: Some("ok".into()),
            },
            ShellVizRow {
                id: "s2".into(),
                index: 1,
                raw: "  | tee out.log".into(),
                pseudo: "Save log".into(),
                segments: vec![],
                state: ShellState::Ok,
                exit_code: Some(0),
                started_ms: Some(300),
                completed_ms: Some(700),
                effects: vec![ShellVizEffect {
                    kind: "fs_write".into(),
                    target: "out.log".into(),
                    detail: None,
                }],
                watches: vec![],
                output: None,
            },
        ],
        total_duration_ms: 700,
    };

    fn view(s: &S, cx: &Cx) -> El<S> {
        col().w(620.0).pad(12.0).child(
            ShellViz::new("sv", labels(), &s.viz, |st: &mut S| &mut st.viz)
                .height(200.0)
                .on_select_row(|st: &mut S, _, sel| st.selection_events.push(sel))
                .build(cx),
        )
    }

    let click = |rt: &mut Runtime<S>, key: &str| {
        let r = rt
            .rect_of(key)
            .unwrap_or_else(|| panic!("missing key `{key}`"));
        let c = r.center();
        rt.pointer_move(c.x, c.y);
        rt.pointer_down(c.x, c.y);
        rt.pointer_up(c.x, c.y);
        rt.frame();
    };

    let mut rt = Runtime::new(
        S {
            viz: ShellVizModel::new(pres),
            selection_events: Vec::new(),
        },
        view,
        (680.0, 560.0),
        1.0,
        false,
    );
    rt.frame();

    // Paused view sleeps cleanly at rest.
    assert!(rt.timer_delay().is_none());

    // Switch Raw -> Pseudo.
    click(&mut rt, "sv:mode:1");
    assert_eq!(rt.state().viz.mode(), ShellVizMode::Pseudo);

    // Toggle all 5 layers.
    click(&mut rt, "sv:layer:color");
    click(&mut rt, "sv:layer:inline");
    click(&mut rt, "sv:layer:idioms");
    click(&mut rt, "sv:layer:effects");
    click(&mut rt, "sv:layer:unwrap");
    assert_eq!(
        rt.state().viz.layers(),
        ShellVizLayers {
            color: false,
            inline: false,
            idioms: false,
            effects: false,
            unwrap: true,
        }
    );

    // Step forward / step back / reset fire `on_select_row` and update the inspector.
    click(&mut rt, "sv:step-forward");
    assert_eq!(rt.state().viz.playback().selected_row, Some(0));
    assert!(rt.rect_of("sv:inspector").is_some());

    click(&mut rt, "sv:step-forward");
    assert_eq!(rt.state().viz.playback().selected_row, Some(1));

    click(&mut rt, "sv:step-back");
    assert_eq!(rt.state().viz.playback().selected_row, Some(0));

    // Play advances playback over time and stops at duration_ms.
    click(&mut rt, "sv:reset");
    assert_eq!(
        rt.state().selection_events,
        vec![Some(0), Some(1), Some(0), None]
    );
    click(&mut rt, "sv:play");
    assert!(rt.state().viz.playback().playing);
    for _ in 0..30 {
        rt.advance(0.05);
        rt.frame();
    }
    assert_eq!(rt.state().viz.playback().position_ms, 700);
    assert!(!rt.state().viz.playback().playing);

    // Reduced-motion mode mounts cleanly at a trail-glow timestamp.
    let mut reduced_rt = Runtime::new(
        S {
            viz: {
                let mut m = rt.state().viz.clone();
                m.seek(400);
                m
            },
            selection_events: Vec::new(),
        },
        view,
        (680.0, 560.0),
        1.0,
        true,
    );
    reduced_rt.frame();
    assert!(reduced_rt.rect_of("sv:item:0").is_some());
}

#[test]
fn agent_conversation_primitives_and_upgrades_mount_and_interact() {
    use weft_kit::{
        AgentBody, AgentChat, AgentChatWords, AgentSession, ApprovalScope, ChatMessage,
        ChecklistItem, ChecklistLabels, ChecklistMode, ChecklistPhase, ChecklistState,
        ContextWords, DeliveryStatus, MessageRole, PhasedChecklist, QuestionWizard,
        QuestionWizardLabels, ReactionItem, StackFrame, StacktraceLabels, StacktraceView,
        SubagentLabels, SubagentRow, SubagentStats, SubagentStatus, SuggestionChip,
        SuggestionChips, SuggestionLayout, ToolCall, ToolCallCard, ToolCallWords, ToolDetail,
        ToolStatus, TraceFrame, TraceStatus, TraceStep, TraceTimeline, TraceTimelineLabels,
        WizardMode, WizardOption, WizardQuestion,
    };

    struct PrimState {
        trace_open: bool,
        opened_src: Option<(String, usize)>,
        frame_sel: Option<usize>,
        frame_copied: Option<usize>,
        wizard_questions: Vec<WizardQuestion>,
        wizard_step: usize,
        wizard_submitted: bool,
        activated_chip: Option<String>,
        checklist_done: bool,
        checklist_mode: ChecklistMode,
        subagent_open: bool,
        approved_scope: Option<ApprovalScope>,
        tool_copied: bool,
        tool_opened: bool,
        tool_rerun: bool,
        reacted_id: Option<String>,
        session: AgentSession<PrimState>,
        chat_chip: Option<String>,
        chat_wizard_sub: Option<String>,
    }

    let mut session: AgentSession<PrimState> = AgentSession::new();
    session.push(
        "e-trace",
        AgentBody::Trace {
            steps: vec![TraceStep::new("st1", "Plan", TraceStatus::Done).details(["step detail"])],
            labels: TraceTimelineLabels {
                heading: "Trace".into(),
                done: "Done".into(),
                ..TraceTimelineLabels::default()
            },
        },
    );
    session.push(
        "e-stack",
        AgentBody::Stacktrace {
            error_type: "RuntimeError".into(),
            message: "failed".into(),
            frames: vec![TraceFrame::from(StackFrame::new("main", "src/main.rs:10"))],
            selected: None,
            labels: StacktraceLabels {
                region: "Stack".into(),
                ..StacktraceLabels::default()
            },
        },
    );
    session.push(
        "e-wiz",
        AgentBody::Questions {
            questions: vec![
                WizardQuestion::new("q1", "Choose", WizardMode::Single)
                    .options([WizardOption::new("a", "Alpha")]),
            ],
            step: 0,
            labels: QuestionWizardLabels {
                title: "Ask".into(),
                back: "Back".into(),
                next: "Next".into(),
                submit: "Submit".into(),
                ..QuestionWizardLabels::default()
            },
        },
    );
    session.push(
        "e-sug",
        AgentBody::Suggestions {
            label: "Follow-ups".into(),
            chips: vec![SuggestionChip::new("more", "Tell me more")],
            layout: SuggestionLayout::Wrap,
        },
    );
    session.push(
        "e-chk",
        AgentBody::Checklist {
            phases: vec![ChecklistPhase::new(
                "ph1",
                "Verify",
                [ChecklistItem::new("i1", "Check", ChecklistState::Pending)],
            )],
            mode: ChecklistMode::Full,
            labels: ChecklistLabels {
                heading: "Checklist".into(),
                compact: "Compact".into(),
                full: "Full".into(),
                ..ChecklistLabels::default()
            },
        },
    );
    session.push(
        "e-sub",
        AgentBody::Subagent {
            name: "Helper".into(),
            role: Some("worker".into()),
            status: SubagentStatus::Running,
            depth: 1,
            thinking: Some("Working".into()),
            active_tool: Some("search".into()),
            retry_in: None,
            stats: SubagentStats::new().elapsed("1.0s").tokens(500),
            open: false,
            labels: SubagentLabels {
                running: "Running".into(),
                ..SubagentLabels::default()
            },
        },
    );

    let init = PrimState {
        trace_open: false,
        opened_src: None,
        frame_sel: Some(0),
        frame_copied: None,
        wizard_questions: vec![
            WizardQuestion::new("q1", "Mode?", WizardMode::Single).options([
                WizardOption::new("fast", "Fast"),
                WizardOption::new("safe", "Safe"),
            ]),
            WizardQuestion::new("q2", "Notes?", WizardMode::FreeText).placeholder("Note"),
        ],
        wizard_step: 0,
        wizard_submitted: false,
        activated_chip: None,
        checklist_done: false,
        checklist_mode: ChecklistMode::Full,
        subagent_open: false,
        approved_scope: None,
        tool_copied: false,
        tool_opened: false,
        tool_rerun: false,
        reacted_id: None,
        session,
        chat_chip: None,
        chat_wizard_sub: None,
    };

    fn prim_view(s: &PrimState, cx: &Cx) -> El<PrimState> {
        let tool_words = ToolCallWords {
            waiting: "Pending".into(),
            running: "Running".into(),
            done: "Done".into(),
            failed: "Failed".into(),
            cancelled: "Cancelled".into(),
            exit: "exit".into(),
            args: "Args".into(),
            output: "Out".into(),
            copy: "Copy".into(),
            ask: "Allow?".into(),
            approve: "Approve".into(),
            deny: "Deny".into(),
            approve_once: "Once".into(),
            approve_session: "Session".into(),
            approve_always: "Always".into(),
            approved: "Approved".into(),
            open: "Open".into(),
            rerun: "Rerun".into(),
            ..ToolCallWords::default()
        };
        let chat_words = AgentChatWords {
            transcript: "Transcript".into(),
            composer: "Composer".into(),
            placeholder: "Type".into(),
            send: "Send".into(),
            stop: "Stop".into(),
            stop_key: "esc".into(),
            queued: "Queued".into(),
            remove: "Remove".into(),
            suggestions: "Menu".into(),
            no_match: "None".into(),
            attach: "Attach".into(),
            allow_once: "Once".into(),
            always_allow: "Always".into(),
            deny: "Deny".into(),
            retry: "Retry".into(),
            latest: "Latest".into(),
            sessions: "Sessions".into(),
            new_session: "New".into(),
            plan: "Plan".into(),
            user: "User".into(),
            reply: "Reply".into(),
            replied: "Ready".into(),
            tool: tool_words.clone(),
            context: ContextWords::default(),
        };
        let call = ToolCall::new(
            "Ran",
            "cargo test",
            ToolDetail::Shell {
                command: "cargo test".into(),
                output: "line 1\nline 2\nline 3".into(),
                exit: Some(0),
            },
        )
        .intent("Verify tests")
        .target_kind("shell")
        .preview_lines(2);

        col()
            .w_full()
            .gap(8.0)
            .child(
                TraceTimeline::new(
                    "t-trace",
                    [TraceStep::new("s1", "Inspect", TraceStatus::Done)
                        .details(["detail line"])
                        .sources([(1, "lib.rs")])
                        .expanded(s.trace_open)],
                    TraceTimelineLabels {
                        heading: "Trace".into(),
                        done: "Done".into(),
                        ..TraceTimelineLabels::default()
                    },
                )
                .on_toggle_step(|st: &mut PrimState, _, _| st.trace_open = !st.trace_open)
                .on_open_source(|st: &mut PrimState, _, sid, idx| st.opened_src = Some((sid, idx)))
                .build(cx),
            )
            .child(
                StacktraceView::new(
                    "t-stack",
                    "PanicError",
                    "index out of bounds",
                    [
                        TraceFrame::new("a::b", "src/a.rs")
                            .line(12)
                            .column(4)
                            .highlighted(true)
                            .source_line("let x = v[i];"),
                        TraceFrame::from(StackFrame::new("c::d", "src/c.rs:99")),
                    ],
                    StacktraceLabels {
                        region: "Stack".into(),
                        copy_frame: "Copy".into(),
                        copied: "Copied".into(),
                        app_frame: "App".into(),
                        ..StacktraceLabels::default()
                    },
                )
                .selected(s.frame_sel)
                .copied_frame(s.frame_copied)
                .on_select_frame(|st: &mut PrimState, _, idx| st.frame_sel = Some(idx))
                .on_copy_frame(|st: &mut PrimState, _, idx, _| st.frame_copied = Some(idx))
                .build(cx),
            )
            .child(
                QuestionWizard::new(
                    "t-wiz",
                    s.wizard_questions.clone(),
                    s.wizard_step,
                    QuestionWizardLabels {
                        title: "Clarify".into(),
                        step_prefix: "Step".into(),
                        back: "Back".into(),
                        next: "Next".into(),
                        submit: "Submit".into(),
                        ..QuestionWizardLabels::default()
                    },
                )
                .on_select(|st: &mut PrimState, _, qid, oid| {
                    if let Some(q) = st.wizard_questions.iter_mut().find(|q| q.id == qid) {
                        q.selected = vec![oid];
                    }
                })
                .on_step(|st: &mut PrimState, _, step| st.wizard_step = step)
                .on_submit(|st: &mut PrimState, _| st.wizard_submitted = true)
                .build(cx),
            )
            .child(
                SuggestionChips::new(
                    "t-sug",
                    "Suggestions",
                    [
                        SuggestionChip::new("a", "First").icon(Builtin::Zap),
                        SuggestionChip::new("b", "Second"),
                    ],
                )
                .layout(SuggestionLayout::Wrap)
                .on_activate(|st: &mut PrimState, _, id| st.activated_chip = Some(id))
                .build(cx),
            )
            .child(
                PhasedChecklist::new(
                    "t-chk",
                    [ChecklistPhase::new(
                        "p1",
                        "Phase 1",
                        [ChecklistItem::new(
                            "i1",
                            "Task",
                            if s.checklist_done {
                                ChecklistState::Done
                            } else {
                                ChecklistState::Pending
                            },
                        )
                        .note("Check output")],
                    )],
                    ChecklistLabels {
                        heading: "Checklist".into(),
                        compact: "Compact".into(),
                        full: "Full".into(),
                        ..ChecklistLabels::default()
                    },
                )
                .mode(s.checklist_mode)
                .on_toggle_item(|st: &mut PrimState, _, _| st.checklist_done = !st.checklist_done)
                .on_mode(|st: &mut PrimState, _, m| st.checklist_mode = m)
                .build(cx),
            )
            .child(
                SubagentRow::new(
                    "t-sub",
                    "Worker",
                    SubagentStatus::Running,
                    SubagentLabels {
                        running: "Running".into(),
                        tools_suffix: "tools".into(),
                        ..SubagentLabels::default()
                    },
                )
                .depth(9) // verifies clamping to 6
                .thinking("Analyzing")
                .active_tool("grep")
                .retry_in("2s")
                .stats(
                    SubagentStats::new()
                        .elapsed("1.5s")
                        .tokens(1200)
                        .tool_calls(3),
                )
                .open(s.subagent_open)
                .child(text("Nested child"))
                .on_toggle(|st: &mut PrimState, _| st.subagent_open = !st.subagent_open)
                .build(cx),
            )
            .child(
                ToolCallCard::new(
                    "t-tool",
                    "run_cmd",
                    if s.approved_scope.is_some() {
                        ToolStatus::Done
                    } else {
                        ToolStatus::Pending
                    },
                    &tool_words,
                )
                .intent("Execute unit tests")
                .target_kind("shell")
                .exit_code(0)
                .approved(s.approved_scope)
                .preview_lines(1)
                .args("cargo test")
                .result("ok line 1\nok line 2")
                .sub_tools([text("Sub tool")])
                .on_scoped_decision(
                    |st: &mut PrimState, _, scope| st.approved_scope = Some(scope),
                    |_, _| {},
                )
                .on_copy(|st: &mut PrimState, _| st.tool_copied = true)
                .on_open(|st: &mut PrimState, _| st.tool_opened = true)
                .on_rerun(|st: &mut PrimState, _| st.tool_rerun = true)
                .build(cx),
            )
            .child(
                ToolCallCard::row("t-tool-row", &call, &tool_words, |_| {
                    unreachable!("shell row has no diff")
                })
                .build(cx),
            )
            .child(
                ChatMessage::new(
                    "t-msg",
                    "Ada",
                    MessageRole::Assistant,
                    "12:00",
                    "Grouped reply",
                )
                .continued(true)
                .delivery(DeliveryStatus::Sent, "Sent")
                .reactions([ReactionItem::new("up", "Like", Builtin::ThumbsUp, 2, false)])
                .on_react(|st: &mut PrimState, _, id| st.reacted_id = Some(id))
                .build(cx),
            )
            .child(
                AgentChat::new(
                    "t-chat",
                    chat_words,
                    |st: &PrimState| &st.session,
                    |st: &mut PrimState| &mut st.session,
                )
                .on_suggestion(|st: &mut PrimState, _, _, chip| st.chat_chip = Some(chip))
                .on_wizard_submit(|st: &mut PrimState, _, id| st.chat_wizard_sub = Some(id))
                .build(s, cx)
                .h(900.0),
            )
    }

    let mut rt = Runtime::new(init, prim_view, (1000.0, 2600.0), 1.0, false);
    let dl = rt.frame();
    assert!(!dl.cmds.is_empty());

    // 1. TraceTimeline expand & source open
    assert!(rt.press_key("t-trace:step:s1"));
    assert!(rt.state().trace_open);
    let _ = rt.frame();
    assert!(rt.press_key("t-trace:step:s1:src:1"));
    assert_eq!(rt.state().opened_src, Some(("s1".into(), 1)));

    // 2. StacktraceView select & copy
    assert!(rt.press_key("t-stack:frame:1"));
    assert_eq!(rt.state().frame_sel, Some(1));
    assert!(rt.press_key("t-stack:copy:1"));
    assert_eq!(rt.state().frame_copied, Some(1));

    // 3. QuestionWizard select, step, submit
    assert!(rt.press_key("t-wiz:opt:safe"));
    assert_eq!(rt.state().wizard_questions[0].selected, vec!["safe"]);
    assert!(rt.press_key("t-wiz:next"));
    assert_eq!(rt.state().wizard_step, 1);
    let _ = rt.frame();
    assert!(rt.press_key("t-wiz:submit"));
    assert!(rt.state().wizard_submitted);

    // 4. SuggestionChips arrow-key nav & activate
    rt.focus("t-sug:chip:a");
    rt.key_down(&KeyEvent {
        key: "ArrowRight".into(),
        mods: Mods::default(),
    });
    assert!(rt.press_key("t-sug:chip:b"));
    assert_eq!(rt.state().activated_chip.as_deref(), Some("b"));

    // 5. PhasedChecklist toggle item & mode
    assert!(rt.press_key("t-chk:item:i1"));
    assert!(rt.state().checklist_done);
    assert!(rt.press_key("t-chk:mode"));
    assert_eq!(rt.state().checklist_mode, ChecklistMode::Compact);

    // 6. SubagentRow toggle
    assert!(rt.press_key("t-sub:toggle"));
    assert!(rt.state().subagent_open);

    // 7. Upgraded ToolCallCard scoped approval + hover actions
    assert!(rt.press_key("t-tool:act:copy"));
    assert!(rt.press_key("t-tool:act:open"));
    assert!(rt.press_key("t-tool:act:rerun"));
    assert!(rt.state().tool_copied && rt.state().tool_opened && rt.state().tool_rerun);
    assert!(rt.press_key("t-tool:approve:session"));
    assert_eq!(rt.state().approved_scope, Some(ApprovalScope::Session));

    // 8. Upgraded ChatMessage reaction
    assert!(rt.press_key("t-msg:reactions:up"));
    assert_eq!(rt.state().reacted_id.as_deref(), Some("up"));

    // 9. Upgraded AgentChat / AgentSession interactions on all 6 new AgentBody variants
    assert!(rt.press_key("t-chat:e:e-trace:step:st1"));
    assert!(rt.press_key("t-chat:e:e-stack:frame:0"));
    assert!(rt.press_key("t-chat:e:e-wiz:opt:a"));
    assert!(rt.press_key("t-chat:e:e-wiz:submit"));
    assert_eq!(rt.state().chat_wizard_sub.as_deref(), Some("e-wiz"));
    assert!(rt.press_key("t-chat:e:e-sug:chip:more"));
    assert_eq!(rt.state().chat_chip.as_deref(), Some("more"));
    assert!(rt.press_key("t-chat:e:e-chk:item:i1"));
    assert!(rt.press_key("t-chat:e:e-chk:mode"));
    assert!(rt.press_key("t-chat:e:e-sub:toggle"));
    let _ = rt.frame();
}

#[test]
fn harness_views_and_table_cells_mount_and_interact() {
    use std::collections::BTreeSet;
    use std::rc::Rc;

    use weft::{Builtin, Cx, El, KeyEvent, Mods, Picture, Runtime, Theme, col};
    use weft_kit::{
        AnnotatedImage, AnnotatedImageLabels, Attachment, AttachmentCard, AttachmentCardLabels,
        AttachmentState, CatalogEntry, CatalogGroup, CatalogPicker, CatalogPickerLabels,
        CatalogPickerModel, CatalogScope, CommentEntry, CommentThreadLabels, DocCommentsLabels,
        DocCommentsView, DocThread, EffortIndicator, EffortLabels, EffortLevel, ElapsedFormat,
        ElapsedLabels, ElapsedTimer, ImageAnnotation, MeterPart, PrefsNode, PrefsSection,
        PrefsTree, PrefsTreeLabels, PrefsValue, RateCounter, StatusBar, StatusBarItem,
        TableCellAction, TableCellBadge, TableCellMeter, TableCellSpark, TableCellStatus, Tone,
    };

    struct S {
        status_clicked: bool,
        table_clicked: bool,
        att_previewed: bool,
        att_retried: bool,
        att_removed: bool,
        effort: EffortLevel,
        picker: CatalogPickerModel,
        picker_confirmed: Option<String>,
        prefs_sections: Vec<PrefsSection>,
        prefs_collapsed: BTreeSet<String>,
        prefs_active: Option<String>,
        prefs_reset_id: Option<String>,
        annotations: Vec<ImageAnnotation>,
        show_ann: bool,
        ann_selected: Option<usize>,
        doc_editing: bool,
        doc_heading: String,
        doc_resolved: bool,
        pic: Picture,
    }

    fn view(s: &S, cx: &Cx) -> El<S> {
        let effort_labels = EffortLabels::new(
            "Effort",
            [
                "Off".into(),
                "Min".into(),
                "Low".into(),
                "Normal".into(),
                "Med".into(),
                "High".into(),
                "VHigh".into(),
                "Max".into(),
                "Auto".into(),
            ],
        );
        let elapsed_labels = ElapsedLabels {
            name: "Elapsed".into(),
            seconds: "s".into(),
            minutes: "m".into(),
            hours: "h".into(),
            negative_prefix: "-".into(),
        };
        let att_labels = AttachmentCardLabels {
            remove: "Remove".into(),
            preview: "Preview".into(),
            retry: "Retry".into(),
            uploading: "Uploading".into(),
            ..AttachmentCardLabels::default()
        }
        .with_units("B", "KB", "MB", "GB");

        let picker_labels = CatalogPickerLabels {
            name: "Catalog".into(),
            search_label: "Search".into(),
            search_placeholder: "Search…".into(),
            all_scopes: "All".into(),
            empty: "Empty".into(),
            confirm_prompt: "Apply".into(),
            confirm_action: "Confirm".into(),
            cancel_action: "Cancel".into(),
            primary_action: "Select".into(),
            clear_filters: "Clear".into(),
            count: Rc::new(|n| format!("{n}")),
        };

        let prefs_labels = PrefsTreeLabels {
            name: "Prefs".into(),
            search_label: "Search".into(),
            search_placeholder: "Filter…".into(),
            empty: "Empty".into(),
            reset: "Reset".into(),
            decrease: "Dec".into(),
            increase: "Inc".into(),
            modified_badge: "Mod".into(),
        };

        let ann_labels = AnnotatedImageLabels {
            name: "Capture".into(),
            toggle_overlay: "Toggle".into(),
            undo: "Undo".into(),
            clear: "Clear".into(),
            count: Rc::new(|n| format!("{n}")),
        };

        let doc_labels = DocCommentsLabels {
            name: "Doc".into(),
            outline_title: "Outline".into(),
            comments_title: "Comments".into(),
            edit: "Edit".into(),
            preview: "Preview".into(),
            editor_label: "Source".into(),
            empty_comments: "None".into(),
            thread: CommentThreadLabels {
                name: "Thread".into(),
                count: Rc::new(|n| format!("{n}")),
                resolve: "Resolve".into(),
                resolved: "Resolved".into(),
                reply: "Reply".into(),
                placeholder: "Reply…".into(),
                send: "Send".into(),
            },
        };

        let att = Attachment::new("a1", "notes.md");

        col()
            .w(960.0)
            .gap(10.0)
            .child(
                StatusBar::new()
                    .key("hv-sb")
                    .leading(
                        StatusBarItem::new("Build")
                            .key("hv-sb-item")
                            .icon(Builtin::Zap)
                            .tone(Tone::Warning)
                            .badge("2")
                            .tooltip("Build warnings")
                            .on_press(|st: &mut S, _| st.status_clicked = true),
                    )
                    .build(cx),
            )
            .child(
                TableCellMeter::new("CPU", 0.65)
                    .key("hv-tcm")
                    .readout("65%")
                    .build(cx),
            )
            .child(
                TableCellMeter::new("Mix", 0.5)
                    .key("hv-tcm-parts")
                    .parts([
                        MeterPart::new("A", 0.3, Tone::Accent),
                        MeterPart::new("B", 0.2, Tone::Warning),
                    ])
                    .build(cx),
            )
            .child(
                TableCellSpark::new("hv-tcs", "Trend", [10.0, 14.0, 12.0, 18.0])
                    .delta("+8%")
                    .build(cx),
            )
            .child(
                TableCellStatus::new(Tone::Success, "Healthy")
                    .key("hv-tcst")
                    .detail("99.9%")
                    .build(cx),
            )
            .child(
                TableCellBadge::new("v1")
                    .key("hv-tcb")
                    .tone(Tone::Accent)
                    .build(cx),
            )
            .child(
                TableCellAction::new("hv-tca", "Open")
                    .icon(Builtin::Eye)
                    .tooltip("Open item")
                    .on_press(|st: &mut S, _| st.table_clicked = true)
                    .build(cx),
            )
            .child(
                AttachmentCard::from_attachment("hv-att-ready", &att, att_labels.clone())
                    .bytes(4096)
                    .on_preview(|st: &mut S, _| st.att_previewed = true)
                    .on_remove(|st: &mut S, _| st.att_removed = true)
                    .build(cx),
            )
            .child(
                AttachmentCard::new("hv-att-err", "data.bin", att_labels)
                    .state(AttachmentState::Error("Failed".into()))
                    .on_retry(|st: &mut S, _| st.att_retried = true)
                    .build(cx),
            )
            .child(
                EffortIndicator::new("hv-effort", s.effort, effort_labels)
                    .selector(true)
                    .on_change(|st: &mut S, _, lvl| st.effort = lvl)
                    .build(cx),
            )
            .child(
                ElapsedTimer::new("hv-timer", 75.0, elapsed_labels.clone())
                    .format(ElapsedFormat::Short)
                    .live(true)
                    .build(cx),
            )
            .child(
                ElapsedTimer::new("hv-countdown", -12.0, elapsed_labels)
                    .format(ElapsedFormat::Clock)
                    .build(cx),
            )
            .child(
                RateCounter::new("hv-rate", 52.4, "tok/s")
                    .trend(Some(1.5))
                    .build(cx),
            )
            .child(
                CatalogPicker::new("hv-cp", picker_labels, &s.picker, |st: &mut S| {
                    &mut st.picker
                })
                .scopes([CatalogScope::new("ws", "Workspace")])
                .tabs([("m", "Models"), ("t", "Tools")])
                .filter_tags(["fast"])
                .groups([CatalogGroup::new("g1", "Core")])
                .entries([
                    CatalogEntry::new("e1", "Alpha", "g1")
                        .scope("ws")
                        .tab("m")
                        .tags(["fast"])
                        .facts([("Ctx", "128k")]),
                    CatalogEntry::new("e2", "Beta", "g1")
                        .scope("ws")
                        .tab("t")
                        .tags(["fast"]),
                ])
                .height(140.0)
                .require_confirm(true)
                .on_confirm(|st: &mut S, _, id| st.picker_confirmed = Some(id))
                .build(cx),
            )
            .child(
                PrefsTree::new("hv-pt", prefs_labels, s.prefs_sections.clone())
                    .collapsed(s.prefs_collapsed.iter().cloned())
                    .active(s.prefs_active.clone())
                    .on_toggle_section(|st: &mut S, _, id| {
                        if !st.prefs_collapsed.remove(&id) {
                            st.prefs_collapsed.insert(id);
                        }
                    })
                    .on_focus_node(|st: &mut S, _, id| st.prefs_active = Some(id))
                    .on_change(|st: &mut S, _, id, val| {
                        for sec in &mut st.prefs_sections {
                            if let Some(n) = sec.nodes.iter_mut().find(|n| n.id == id) {
                                n.value = val.clone();
                                n.modified = true;
                            }
                        }
                    })
                    .on_reset(|st: &mut S, _, id| st.prefs_reset_id = Some(id))
                    .build(cx),
            )
            .child(
                AnnotatedImage::new("hv-ai", s.pic.clone(), ann_labels.clone())
                    .annotations(s.annotations.clone())
                    .size(320.0, 180.0)
                    .show_annotations(s.show_ann)
                    .selected(s.ann_selected)
                    .on_select(|st: &mut S, _, idx| st.ann_selected = Some(idx))
                    .on_toggle_overlay(|st: &mut S, _| st.show_ann = !st.show_ann)
                    .on_undo(|st: &mut S, _| {
                        st.annotations.pop();
                    })
                    .build(cx),
            )
            .child(
                // Zero-dimension canvas guard check (must not panic or emit NaN)
                AnnotatedImage::new("hv-ai-zero", s.pic.clone(), ann_labels)
                    .annotations([ImageAnnotation::Arrow {
                        from: (f32::NAN, f32::INFINITY),
                        to: (2.0, -1.0),
                        tone: Tone::Danger,
                        stroke: f32::NAN,
                    }])
                    .size(0.0, 0.0)
                    .build(cx),
            )
            .child(
                DocCommentsView::new(
                    "hv-dc",
                    doc_labels,
                    "# Spec\n\n## Section A\n\nBody text.\n\n## Section B\n\nMore text.",
                )
                .editing(s.doc_editing)
                .active_heading(s.doc_heading.clone())
                .threads([DocThread::new(
                    "t1",
                    "section-a",
                    [CommentEntry::new("Ada", "1m", "Review note", Tone::Accent)],
                )
                .resolved(s.doc_resolved)])
                .on_toggle_edit(|st: &mut S, _| st.doc_editing = !st.doc_editing)
                .on_jump_heading(|st: &mut S, _, id| st.doc_heading = id)
                .on_toggle_resolved(|st: &mut S, _, _| st.doc_resolved = !st.doc_resolved)
                .build(cx),
            )
    }

    let state = S {
        status_clicked: false,
        table_clicked: false,
        att_previewed: false,
        att_retried: false,
        att_removed: false,
        effort: EffortLevel::Normal,
        picker: CatalogPickerModel::new(),
        picker_confirmed: None,
        prefs_sections: vec![PrefsSection::new(
            "s1",
            "General",
            [
                PrefsNode::new("n-toggle", "Flag", PrefsValue::Toggle(false)).modified(true),
                PrefsNode::new(
                    "n-choice",
                    "Mode",
                    PrefsValue::Choice {
                        selected: "a".into(),
                        options: vec![("a".into(), "A".into()), ("b".into(), "B".into())],
                    },
                ),
                PrefsNode::new(
                    "n-multi",
                    "Tags",
                    PrefsValue::MultiChoice {
                        selected: vec!["x".into()],
                        options: vec![("x".into(), "X".into()), ("y".into(), "Y".into())],
                    },
                ),
                PrefsNode::new(
                    "n-text",
                    "Name",
                    PrefsValue::Text {
                        value: "hello".into(),
                        placeholder: String::new(),
                    },
                ),
                PrefsNode::new(
                    "n-num",
                    "Limit",
                    PrefsValue::Number {
                        value: 2.0,
                        min: 1.0,
                        max: 4.0,
                        step: 1.0,
                        unit: "x".into(),
                    },
                ),
            ],
        )],
        prefs_collapsed: BTreeSet::new(),
        prefs_active: Some("n-toggle".into()),
        prefs_reset_id: None,
        annotations: vec![
            ImageAnnotation::Pen {
                points: vec![(0.1, 0.1), (0.2, 0.2)],
                tone: Tone::Accent,
                stroke: 2.0,
            },
            ImageAnnotation::Marker {
                points: vec![(0.2, 0.3), (0.6, 0.3)],
                tone: Tone::Warning,
                stroke: 10.0,
            },
            ImageAnnotation::Box {
                x: 0.1,
                y: 0.2,
                w: 0.3,
                h: 0.3,
                tone: Tone::Success,
                stroke: 2.0,
            },
            ImageAnnotation::Ellipse {
                cx: 0.5,
                cy: 0.5,
                rx: 0.1,
                ry: 0.1,
                tone: Tone::Accent,
                stroke: 2.0,
            },
            ImageAnnotation::Arrow {
                from: (0.1, 0.8),
                to: (0.4, 0.6),
                tone: Tone::Danger,
                stroke: 2.0,
            },
            ImageAnnotation::Redact {
                x: 0.6,
                y: 0.6,
                w: 0.2,
                h: 0.1,
            },
            ImageAnnotation::Step {
                x: 0.5,
                y: 0.2,
                number: 1,
                tone: Tone::Accent,
            },
            ImageAnnotation::Text {
                x: 0.5,
                y: 0.4,
                body: "Note".into(),
                tone: Tone::Warning,
            },
        ],
        show_ann: true,
        ann_selected: None,
        doc_editing: false,
        doc_heading: String::new(),
        doc_resolved: false,
        pic: Picture::from_bytes(Vec::<u8>::new()),
    };

    for theme in [Theme::light(), Theme::dark()] {
        let mut rt = Runtime::new(
            S {
                status_clicked: false,
                table_clicked: false,
                att_previewed: false,
                att_retried: false,
                att_removed: false,
                effort: state.effort,
                picker: state.picker.clone(),
                picker_confirmed: None,
                prefs_sections: state.prefs_sections.clone(),
                prefs_collapsed: BTreeSet::new(),
                prefs_active: state.prefs_active.clone(),
                prefs_reset_id: None,
                annotations: state.annotations.clone(),
                show_ann: true,
                ann_selected: None,
                doc_editing: false,
                doc_heading: String::new(),
                doc_resolved: false,
                pic: state.pic.clone(),
            },
            view,
            (1024.0, 2600.0),
            1.0,
            false,
        );
        rt.set_theme(theme);
        let dl = rt.frame();
        assert!(!dl.cmds.is_empty());

        // StatusBar upgraded item + TableCellAction
        assert!(rt.press_key("hv-sb-item"));
        assert!(rt.state().status_clicked);
        assert!(rt.press_key("hv-tca"));
        assert!(rt.state().table_clicked);

        // AttachmentCard actions
        assert!(rt.press_key("hv-att-ready:preview"));
        assert!(rt.state().att_previewed);
        assert!(rt.press_key("hv-att-ready:remove"));
        assert!(rt.state().att_removed);
        assert!(rt.press_key("hv-att-err:retry"));
        assert!(rt.state().att_retried);

        // EffortIndicator selector + keyboard step
        assert!(rt.press_key("hv-effort:opt:7"));
        assert_eq!(rt.state().effort, EffortLevel::Max);
        rt.focus("hv-effort:cycle");
        rt.key_down(&KeyEvent {
            key: "ArrowRight".into(),
            mods: Mods::default(),
        });
        assert_eq!(rt.state().effort, EffortLevel::Adaptive);

        // CatalogPicker confirm strip flow
        assert!(rt.press_key("hv-cp:item:e1"));
        assert_eq!(rt.state().picker.confirming(), Some("e1"));
        let _ = rt.frame();
        assert!(rt.press_key("hv-cp:confirm"));
        assert_eq!(rt.state().picker_confirmed.as_deref(), Some("e1"));

        // PrefsTree interactions + keyboard nav
        assert!(rt.press_key("hv-pt:node:n-toggle:toggle"));
        assert!(rt.press_key("hv-pt:node:n-choice:opt:b"));
        assert!(rt.press_key("hv-pt:node:n-multi:mopt:y"));
        assert!(rt.press_key("hv-pt:node:n-num:inc"));
        assert!(rt.press_key("hv-pt:node:n-toggle:reset"));
        assert_eq!(rt.state().prefs_reset_id.as_deref(), Some("n-toggle"));
        rt.focus("hv-pt");
        rt.key_down(&KeyEvent {
            key: "ArrowDown".into(),
            mods: Mods::default(),
        });
        assert_eq!(rt.state().prefs_active.as_deref(), Some("n-choice"));

        // AnnotatedImage select, toggle, undo
        assert!(rt.press_key("hv-ai:ann:6"));
        assert_eq!(rt.state().ann_selected, Some(6));
        assert!(rt.press_key("hv-ai:toggle"));
        assert!(!rt.state().show_ann);
        assert!(rt.press_key("hv-ai:undo"));
        assert_eq!(rt.state().annotations.len(), 7);

        // DocCommentsView edit toggle & thread resolve
        assert!(rt.press_key("hv-dc:mode"));
        assert!(rt.state().doc_editing);
        assert!(rt.press_key("hv-dc:thread:t1:resolve"));
        assert!(rt.state().doc_resolved);
    }
}

#[test]
fn genui_view_streaming_reactive_bindings_validation_and_actions() {
    use weft_genui::{ActionSpec, ValidationErrorKind, Value};
    use weft_kit::{GenUiActionEvent, GenUiLabels, GenUiSession, GenUiView, MAX_ACTION_LOG};

    struct State {
        session: GenUiSession,
        labels: GenUiLabels,
        assistant_msgs: Vec<String>,
        opened_urls: Vec<String>,
        tool_calls: Vec<String>,
    }

    let labels = GenUiLabels::new()
        .region("GenUI Test")
        .submit("Send")
        .reset("Clear")
        .on_format_validation_error(|k| match k {
            ValidationErrorKind::Required => "Required field".to_string(),
            ValidationErrorKind::InvalidEmail => "Invalid email".to_string(),
            _ => "Invalid".to_string(),
        });

    let mut session = GenUiSession::new();
    session.push_str(
        "$env = \"staging\"\n$email = \"\"\nroot = Stack([hdr, frm, acts], \"vertical\", \"sm\")\n\
         hdr = CardHeader(\"Deploy\", \"Streaming\", $env)\n",
    );
    assert!(session.tree().root.is_some());

    session.push_str(
        "frm = Form(\"f1\", [fc], \"Approve\", @ToAssistant(@Concat(\"Ok: \", $email)), \"Reset\")\n\
         fc = FormControl(\"Email\", inp, \"Work email\", true)\n\
         inp = Input(\"email\", \"a@b.com\", \"email\", { required: true, email: true }, $email)\n\
         acts = Buttons([b_set, b_bad_url, b_good_url, b_tool])\n\
         b_set = Button(\"Prod\", @Set($env, \"prod\"), \"secondary\")\n\
         b_bad_url = Button(\"Bad\", @OpenUrl(\"javascript:alert(1)\"), \"danger\")\n\
         b_good_url = Button(\"Good\", @OpenUrl(\"https://weft.dev\"), \"secondary\")\n\
         b_tool = Button(\"Tool\", @CallTool(\"deploy\", { env: \"prod\" }), \"primary\")\n",
    );
    session.finish();

    let state = State {
        session,
        labels,
        assistant_msgs: Vec::new(),
        opened_urls: Vec::new(),
        tool_calls: Vec::new(),
    };
    fn view_state(s: &State, cx: &Cx) -> El<State> {
        GenUiView::new("gv", &s.session, s.labels.clone())
            .bind(|s: &mut State| &mut s.session)
            .on_to_assistant(|s: &mut State, _, msg, _, _| s.assistant_msgs.push(msg))
            .on_open_url(|s: &mut State, _, url| s.opened_urls.push(url))
            .on_tool_call(|s: &mut State, _, tool, _| s.tool_calls.push(tool))
            .build(cx)
    }
    let mut rt = Runtime::new(state, view_state, (800.0, 600.0), 1.0, false);
    rt.frame();

    // 1. Submitting invalid empty form blocks @ToAssistant and records Required error.
    assert!(rt.press_key("gv:submit:f1"));
    rt.frame();
    assert!(rt.state().assistant_msgs.is_empty());
    assert_eq!(
        rt.state().session.validation_errors().get("email"),
        Some(&ValidationErrorKind::Required)
    );
    assert!(rt.rect_of("gv:input:email:err").is_some());

    // 2. Typing a valid email updates $email reactively and lets submit succeed.
    assert!(rt.focus("gv:input:email:input"));
    assert!(rt.ime_insert("ops@example.com", None));
    rt.frame();
    assert_eq!(
        rt.state().session.store().get_var("email"),
        Value::String("ops@example.com".into())
    );
    assert!(rt.press_key("gv:submit:f1"));
    rt.frame();
    assert!(rt.state().session.validation_errors().is_empty());
    assert_eq!(rt.state().assistant_msgs, vec!["Ok: ops@example.com"]);

    // 3. @Set mutates reactive state, @OpenUrl guards URLs, @CallTool dispatches.
    assert!(rt.press_key("gv:root:c2:b0"));
    assert_eq!(
        rt.state().session.store().get_var("env"),
        Value::String("prod".into())
    );
    assert!(rt.press_key("gv:root:c2:b1"));
    assert!(rt.state().opened_urls.is_empty());
    assert!(rt.press_key("gv:root:c2:b2"));
    assert_eq!(rt.state().opened_urls, vec!["https://weft.dev"]);
    assert!(rt.press_key("gv:root:c2:b3"));
    assert_eq!(rt.state().tool_calls, vec!["deploy"]);

    // 4. Bounded action log never exceeds MAX_ACTION_LOG (256).
    let mut cap_sess = GenUiSession::new();
    for i in 0..(MAX_ACTION_LOG + 40) {
        cap_sess.execute_action(
            &ActionSpec::ToAssistant {
                message: format!("m{i}"),
                context: None,
            },
            Default::default(),
        );
    }
    assert_eq!(cap_sess.action_log().len(), MAX_ACTION_LOG);
    assert!(matches!(
        cap_sess.action_log().last(),
        Some(GenUiActionEvent::ToAssistant { message, .. })
            if message.as_str() == format!("m{}", MAX_ACTION_LOG + 39)
    ));

    // 5. Wire JSONL interop materializes cleanly inside GenUiSession.
    let mut wire_sess = GenUiSession::new();
    wire_sess
        .push_wire_line(r#"{"createSurface":{"surfaceId":"s1"}}"#)
        .expect("createSurface");
    wire_sess
        .push_wire_line(
            r#"{"updateComponents":{"surfaceId":"s1","components":[{"id":"r","kind":"Text","props":{"content":"Wire OK"}}]}}"#,
        )
        .expect("updateComponents");
    wire_sess
        .push_wire_line(r#"{"beginRendering":{"surfaceId":"s1","root":"r"}}"#)
        .expect("beginRendering");
    assert_eq!(
        wire_sess
            .tree()
            .root
            .as_ref()
            .and_then(|n| n.component_name()),
        Some("Text")
    );
}

#[test]
fn genui_all_charts_agent_chat_and_streaming_studio_mount_cleanly() {
    use weft_kit::{
        AgentChat, AgentChatWords, AgentSession, ContextWords, GenUiLabels, GenUiRenderer,
        GenUiSession, GenUiView, ToolCallWords,
    };

    let dsl = r#"root = Stack([b, l, p, r, h, s], "vertical", "sm")
b = BarChart("Bars", [{ label: "A", value: 10 }, { label: "B", value: 25 }])
l = LineChart("Lines", [{ name: "S1", values: [1, 4, 2, 5] }], true)
p = PieChart("Slices", [{ label: "X", value: 60 }, { label: "Y", value: 40 }], true)
r = RadarChart("Radar", ["Speed", "Safety", "UX"], [{ name: "Now", values: [90, 95, 88] }])
h = Heatmap("Heat", ["R1", "R2"], ["C1", "C2"], [[1, 4], [2, 5]])
s = Sparkline([3, 5, 4, 8, 7], "success")"#;

    let mut session = GenUiSession::new();
    session.push_str(dsl);
    session.finish();
    assert!(
        session.tree().diagnostics.is_empty(),
        "unexpected chart DSL diagnostics: {:?}",
        session.tree().diagnostics
    );

    struct DemoState {
        session: GenUiSession,
        labels: GenUiLabels,
    }
    let labels = GenUiLabels::new()
        .region("Charts")
        .studio_headings("DSL", "Preview", "Actions", "Empty");

    // 1. All 6 chart adapters mount with non-zero layout bounds.
    fn view_charts(s: &DemoState, cx: &Cx) -> El<DemoState> {
        GenUiView::new("charts", &s.session, s.labels.clone()).build(cx)
    }
    let mut rt_charts = Runtime::new(
        DemoState {
            session: session.clone(),
            labels: labels.clone(),
        },
        view_charts,
        (900.0, 1400.0),
        1.0,
        false,
    );
    rt_charts.frame();
    assert!(rt_charts.rect_of("charts").is_some_and(|r| r.h > 200.0));

    // 2. Streaming GenUiRenderer studio mounts cleanly with savings readout and preview.
    fn view_studio(s: &DemoState, cx: &Cx) -> El<DemoState> {
        GenUiRenderer::new("studio", "", 0)
            .streaming(&s.session, &s.labels)
            .build(cx)
    }
    let mut rt_studio = Runtime::new(
        DemoState {
            session: session.clone(),
            labels: labels.clone(),
        },
        view_studio,
        (1000.0, 900.0),
        1.0,
        false,
    );
    rt_studio.frame();
    assert!(rt_studio.rect_of("studio:stream").is_some());
    assert!(rt_studio.rect_of("studio:preview").is_some());
    assert!(rt_studio.rect_of("studio:savings").is_some());
    assert!(rt_studio.rect_of("studio:log").is_some());

    // 3. AgentChat renders inline AgentBody::GenUi without altering AgentChatWords.
    struct ChatApp {
        chat: AgentSession<ChatApp>,
        words: AgentChatWords,
    }
    let mut chat = AgentSession::new();
    chat.push_genui("g1", session, labels);
    let words = AgentChatWords {
        transcript: "Transcript".into(),
        composer: "Message".into(),
        placeholder: "Write...".into(),
        send: "Send".into(),
        stop: "Stop".into(),
        stop_key: "esc".into(),
        queued: "Queued".into(),
        remove: "Remove".into(),
        suggestions: "Suggestions".into(),
        no_match: "No match".into(),
        attach: "Attach".into(),
        allow_once: "Allow".into(),
        always_allow: "Always".into(),
        deny: "Deny".into(),
        retry: "Retry".into(),
        latest: "Latest".into(),
        sessions: "Sessions".into(),
        new_session: "New".into(),
        plan: "Plan".into(),
        user: "User".into(),
        reply: "Reply".into(),
        replied: "Ready".into(),
        tool: ToolCallWords::default(),
        context: ContextWords::default(),
    };
    fn view_chat(s: &ChatApp, cx: &Cx) -> El<ChatApp> {
        AgentChat::new(
            "ac",
            s.words.clone(),
            |s: &ChatApp| &s.chat,
            |s: &mut ChatApp| &mut s.chat,
        )
        .build(s, cx)
    }
    let mut rt_chat = Runtime::new(
        ChatApp { chat, words },
        view_chat,
        (900.0, 700.0),
        1.0,
        false,
    );
    rt_chat.frame();
    assert!(rt_chat.rect_of("ac:e:g1").is_some());
}
