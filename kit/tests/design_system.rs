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
    DateTimeField, DateTimeValue, DateValue, DisclosureState, Divider, Edge, Grip, HourCycle, Hsv,
    ImageZoom, IndentStyle, InputOtp, InputOtpModel, Keybind, KeybindVariant, LineChart,
    LineSeries, List, ListItem, ListNav, Note, NoteStepStatus, Pagination, PopupItem, PopupList,
    ProgressCircle, RangeSlider, RangeSliderModel, Rating, RollingText, RovingAxis, RovingFocus,
    RovingOutcome, ScrollBar, SettingsCard, SettingsRow, Sheet, ShortcutChord, ShortcutRecorder,
    ShortcutRecorderModel, Skeleton, SortableItem, SortableList, Spinner, Split, SplitAxis,
    StatCard, StepItem, StepState, Steps, Swatch, SwatchPicker, TextInput, Textarea, TimeField,
    TimeValue, Toggle, ToggleGroup, ToggleGroupItem, Tone, Tooltip, TooltipModel, WindowTitlebar,
    ZoomPan, ZoomPanModel,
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
        .child(
            Keybind::new(["⌘", "K"])
                .variant(KeybindVariant::Boxed)
                .build(cx),
        )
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
                .selected(s.date.selected())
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
                .hour_cycle(HourCycle::H12)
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

    // Step time field hour
    assert!(rt.press_key("tf:hh"));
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
    assert_eq!(
        rt.state().date.selected(),
        Some(DateValue::new(2026, 12, 10))
    );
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
    }

    let mut rt = Runtime::new(S { q: "weft".into() }, view, (600.0, 500.0), 1.0, false);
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
}

#[test]
fn common_ui_bug_source_invariants() {
    use std::fs;
    use std::path::Path;

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest.join("src");
    let mut raw_hover_hits = Vec::new();
    let mut missing_scale = Vec::new();
    let mut raw_scale_literals = Vec::new();

    for entry in fs::read_dir(&src_dir).expect("read kit/src") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let text = fs::read_to_string(&path).expect("read source");

        for (idx, line) in text.lines().enumerate() {
            if line.contains(".hover_fill(c.overlay)")
                || line.contains(".hover_fill(t.colors.overlay)")
                || line.contains(".hover_fill(c.sunken)")
                || line.contains(".hover_fill(t.colors.sunken)")
            {
                raw_hover_hits.push(format!("{name}:{}", idx + 1));
            }
            if name != "look.rs" && line.contains(".pressed_scale(0.") {
                raw_scale_literals.push(format!("{name}:{}", idx + 1));
            }
        }
        if text.contains("Role::Button") && !text.contains("pressed_scale") {
            missing_scale.push(name);
        }
    }

    assert!(
        raw_hover_hits.is_empty(),
        "Raw surface hover fills found (use hover(t) or hover_surface(t, base)): {raw_hover_hits:?}"
    );
    assert!(
        missing_scale.is_empty(),
        "Role::Button modules missing pressed_scale animation: {missing_scale:?}"
    );
    assert!(
        raw_scale_literals.is_empty(),
        "Raw float pressed_scale literals found (use look::PRESS_SCALE*): {raw_scale_literals:?}"
    );
}

#[test]
fn layer_dependency_boundaries_are_respected() {
    use std::collections::HashMap;
    use std::fs;
    use std::path::Path;

    // Layer 1: foundations < Layer 2: primitives < Layer 3: controls & dataviz
    // < Layer 4: modules < Layer 5: blocks
    let layers: [(u8, &[&str]); 5] = [
        (1, &["look", "choice", "headless", "selection"]),
        (
            2,
            &[
                "action_bar",
                "animated_text",
                "badge",
                "breadcrumb",
                "button",
                "containers",
                "context_menu",
                "description_list",
                "dialog",
                "dock",
                "file_kind",
                "hover",
                "kinetic",
                "link",
                "menubar",
                "notes",
                "ops_alarms",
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
                "shaders",
                "showcase",
                "sidebar",
                "snippet",
                "split",
                "status_bar",
                "status_dot",
                "strength",
                "surface",
                "tab_group",
                "tabs",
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
                "number",
                "number_field",
                "radio_cards",
                "range_slider",
                "search",
                "segmented",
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
                "chart",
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
                "agent_studio",
                "agent_ui",
                "ai_ops",
                "app_patterns",
                "chat_ui",
                "code_editor",
                "code_view",
                "command",
                "commerce_nav",
                "compare_slider",
                "composer",
                "desktop_pro",
                "enterprise",
                "hotkey_sheet",
                "image_zoom",
                "inspector",
                "kanban",
                "media",
                "motion_kit",
                "node_graph",
                "page",
                "prompt_grid",
                "settings",
                "studio_collab",
                "suggest",
                "terminal",
                "tokens_suite",
                "waveform",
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
    let mut unassigned = Vec::new();
    let mut violations = Vec::new();

    for entry in fs::read_dir(&src_dir).expect("read kit/src") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if stem == "lib" {
            continue;
        }
        let Some(&src_layer) = map.get(stem.as_str()) else {
            unassigned.push(stem);
            continue;
        };
        let text = fs::read_to_string(&path).expect("read");
        let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
        let mut rest = code;
        while let Some(pos) = rest.find("crate::") {
            let after = &rest[pos + 7..];
            let dep_end = after
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(after.len());
            let dep = &after[..dep_end];
            if let Some(&dep_layer) = map.get(dep)
                && dep_layer > src_layer
            {
                violations.push(format!(
                    "L{src_layer} `{stem}` imports higher L{dep_layer} `{dep}`"
                ));
            }
            rest = &after[dep_end..];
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
