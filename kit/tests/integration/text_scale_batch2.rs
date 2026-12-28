//! Verifies WCAG 2.2 SC 1.4.4 (`text_scale`) scaling and WCAG 2.2 SC 2.4.7 (Focus Visible)
//! across `showcase_blocks`, `shaders`, `dataviz_charts`, `agent_ui`, `log_viewer`, and
//! `trace_waterfall`.

use weft::{Builtin, Color, Cx, El, KeyEvent, Rect, Runtime, SystemSettings, col};
use weft_gfx::{Cmd, DisplayList};
use weft_kit::{
    CalendarEvent, CalendarSchedule, CtaBanner, CtaBannerLabels, DeckSlide, DirectoryItem,
    FooterBlock, FooterColumn, FunnelChart, FunnelStage, LogEntry, LogLevel, LogViewer,
    NavigationRail, RailItem, ReasoningCard, ReasoningStep, ResourceDirectory, ScheduleDay,
    ShaderPreset, ShaderStudio, ShowcaseStep, SlideDeckPreview, SourceCitation, SplitShowcase,
    Tone, ToolCallCard, ToolCallWords, ToolStatus, TraceSpan, TraceWaterfall,
};

fn min_text_line_height(list: &DisplayList) -> f32 {
    let mut min_h = f32::INFINITY;
    for cmd in &list.cmds {
        if let Cmd::Text { layout, .. } = cmd {
            for line in &layout.lines {
                if line.height > 0.0 {
                    min_h = min_h.min(line.height);
                }
            }
        }
    }
    assert!(
        min_h.is_finite(),
        "expected at least one rendered text command in display list"
    );
    min_h
}

fn assert_scales_text(name: &str, view: fn(&(), &Cx) -> El<()>) {
    let mut rt = Runtime::new((), view, (1100.0, 900.0), 2.0, false);
    rt.set_system(SystemSettings {
        text_scale: 1.0,
        ..SystemSettings::default()
    });
    let h1 = min_text_line_height(rt.frame());

    rt.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    let h2 = min_text_line_height(rt.frame());

    assert!(
        h2 > h1 * 1.5,
        "{name}: smallest rendered text height must scale > 1.5x at text_scale 2.0 (1x={h1:.2}px, 2x={h2:.2}px)"
    );
}

fn view_showcase_blocks(_: &(), cx: &Cx) -> El<()> {
    col()
        .w_full()
        .gap(12.0)
        .child(
            CtaBanner::new(
                "sc-cta",
                CtaBannerLabels {
                    name: "Call to action".into(),
                    email: "Work email".into(),
                    email_hint: "work@studio.dev".into(),
                },
                "Release ready",
                "Build native apps",
                "Drop components into Rust.",
                "Join waitlist",
            )
            .bullets(["Zero unsafe code", "MIT licensed"])
            .email_input("")
            .build(cx),
        )
        .child(
            ResourceDirectory::new(
                "sc-dir",
                ["All", "Motion"],
                "All",
                [DirectoryItem::new(
                    "r1",
                    "Spring",
                    "Motion",
                    "Physics curve",
                    Builtin::Pin,
                    Tone::Accent,
                )],
            )
            .build(cx),
        )
        .child(
            SplitShowcase::new(
                "sc-tour",
                [ShowcaseStep::new(
                    "Step one",
                    "Detail text",
                    "Preview",
                    "Live",
                    Tone::Accent,
                )],
                0,
            )
            .build(cx),
        )
        .child(
            SlideDeckPreview::new(
                "sc-deck",
                [
                    DeckSlide::new("Intro", "Subtitle", Tone::Accent),
                    DeckSlide::new("Next", "More", Tone::Success),
                ],
                0,
            )
            .build(cx),
        )
        .child(
            FooterBlock::new(
                "sc-foot",
                "Weft",
                "Native UI",
                [FooterColumn::new("Product", ["Docs", "Releases"])],
            )
            .build(cx),
        )
}

fn view_shaders(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        ShaderStudio::new(
            "sh-studio",
            ShaderPreset::Borealis,
            0.25,
            0.85,
            false,
            false,
        )
        .build(cx),
    )
}

fn view_dataviz(_: &(), cx: &Cx) -> El<()> {
    col()
        .w_full()
        .gap(12.0)
        .child(
            FunnelChart::new(
                "dv-funnel",
                "Conversion",
                [
                    FunnelStage::new("Visitors", 12000.0, Tone::Accent),
                    FunnelStage::new("Signups", 4200.0, Tone::Success),
                ],
            )
            .build(cx),
        )
        .child(
            CalendarSchedule::new(
                "dv-cal",
                "Week",
                [ScheduleDay::new("Mon", "12")],
                [CalendarEvent::new("r", 0, 10.0, 11.0, "Release review").tone(Tone::Accent)],
            )
            .build(cx),
        )
}

fn view_agent_ui(_: &(), cx: &Cx) -> El<()> {
    let tool_words = ToolCallWords {
        waiting: "Approval needed".into(),
        ask: "Allow this tool call?".into(),
        approve: "Approve".into(),
        deny: "Deny".into(),
        args: "Args".into(),
        output: "Out".into(),
        ..ToolCallWords::default()
    };
    col()
        .w_full()
        .gap(10.0)
        .child(
            ReasoningCard::new("ag-reason", "Thought for 1.2s", "Plan details")
                .thinking("Thinking")
                .open(true)
                .steps([ReasoningStep::done("Read files").duration("0.4s")])
                .build(cx),
        )
        .child(
            ToolCallCard::new(
                "ag-tool",
                "deploy_release",
                ToolStatus::Pending,
                &tool_words,
            )
            .latency("120ms")
            .args("{\"env\":\"prod\"}")
            .result("ready")
            .build(cx),
        )
        .child(SourceCitation::new("ag-cite", 1, "WCAG 2.2").build(cx))
}

fn view_log_viewer(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        LogViewer::new(
            "dev-logs",
            [LogEntry::new(
                "12:00:00.001",
                LogLevel::Info,
                "weft::kit",
                "Scaled log entry",
            )],
        )
        .build(cx),
    )
}

fn view_trace_waterfall(_: &(), cx: &Cx) -> El<()> {
    col().w_full().child(
        TraceWaterfall::new(
            "dev-trace",
            "Frame",
            [TraceSpan::new("root", "frame", 0, 0.0, 12.5).service("render")],
        )
        .build(cx),
    )
}

#[test]
fn all_six_modules_scale_text_under_text_scale_2x() {
    assert_scales_text("showcase_blocks", view_showcase_blocks);
    assert_scales_text("shaders", view_shaders);
    assert_scales_text("dataviz_charts", view_dataviz);
    assert_scales_text("agent_ui", view_agent_ui);
    assert_scales_text("log_viewer", view_log_viewer);
    assert_scales_text("trace_waterfall", view_trace_waterfall);
}

fn encloses(outer: Rect, inner: Rect, tol: f32) -> bool {
    outer.x <= inner.x + tol
        && outer.y <= inner.y + tol
        && outer.x + outer.w >= inner.x + inner.w - tol
        && outer.y + outer.h >= inner.y + inner.h - tol
        && outer.w <= inner.w + 48.0
        && outer.h <= inner.h + 48.0
}

fn has_visible_focus_border(list: &DisplayList, target: Rect, expected_color: Color) -> bool {
    list.cmds.iter().any(|cmd| {
        if let Cmd::Border {
            rect,
            widths,
            colors,
            ..
        } = cmd
        {
            widths.top > 0.0
                && colors.top.a > 0.0
                && colors.top == expected_color
                && encloses(*rect, target, 4.0)
        } else {
            false
        }
    })
}

fn assert_focus_ring_paints(rt: &mut Runtime<()>, key: &str, expected_color: Color) {
    // Enter keyboard navigation mode so focus rings are visible.
    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "control `{key}` must be focusable");
    // Field frames ease their border into the focus colour, and a view sized by its viewport
    // (a schedule's day columns) takes its width on the next frame; judge the settled frame.
    rt.frame();
    rt.advance(1.0);
    rt.frame();
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("control `{key}` must have a layout rect"));
    let list = rt.frame();
    assert!(
        has_visible_focus_border(list, target, expected_color),
        "control `{key}` at {target:?} must paint a visible focus border ({expected_color:?})"
    );
}

#[test]
fn showcase_blocks_controls_paint_focus_indicators() {
    let mut rt = Runtime::new((), view_showcase_blocks, (1100.0, 2200.0), 2.0, false);
    rt.frame();
    let focus_ring = rt.theme().colors.focus_ring;
    let accent = rt.theme().colors.accent;

    for key in [
        "sc-dir:cat:All",
        "sc-dir:save:r1",
        "sc-tour:step:0",
        "sc-deck:s:0",
        "sc-deck:next",
        "sc-foot:l:Docs",
    ] {
        assert_focus_ring_paints(&mut rt, key, focus_ring);
    }

    // CtaBanner's email field turns its border `c.accent` while the field has focus.
    assert_focus_ring_paints(&mut rt, "sc-cta:email:input", accent);
}

#[test]
fn shaders_and_dataviz_controls_paint_focus_indicators() {
    let mut rt = Runtime::new((), view_shaders, (1100.0, 1400.0), 2.0, false);
    rt.frame();
    let focus_ring = rt.theme().colors.focus_ring;
    for key in [
        "sh-studio:sw:Borealis",
        "sh-studio:step",
        "sh-studio:frost",
        "sh-studio:int:Subtle",
    ] {
        assert_focus_ring_paints(&mut rt, key, focus_ring);
    }

    let mut dv = Runtime::new((), view_dataviz, (1100.0, 1400.0), 2.0, false);
    dv.frame();
    let dv_ring = dv.theme().colors.focus_ring;
    assert_focus_ring_paints(&mut dv, "dv-cal:ev:r", dv_ring);
}

#[test]
fn the_words_of_a_rail_stay_in_their_tiles_at_large_text() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        let items = [
            RailItem::new("a", "Inbox", Builtin::Inbox),
            RailItem::new("b", "Notifications", Builtin::Inbox),
            RailItem::new("c", "Ship", Builtin::Rocket),
        ];
        col().child(NavigationRail::new("rail", "Sections", items, "a").build(cx))
    }
    for text_scale in [1.0, 1.5, 2.0] {
        let mut rt = Runtime::new((), view, (400.0, 800.0), 1.0, false);
        rt.set_system(SystemSettings {
            text_scale,
            ..SystemSettings::default()
        });
        rt.frame();
        for _ in 0..60 {
            rt.advance(1.0 / 60.0);
        }
        let words: Vec<(f32, f32)> = rt
            .frame()
            .cmds
            .iter()
            .filter_map(|cmd| match cmd {
                Cmd::Text { origin, layout, .. } => Some((origin.y, origin.y + layout.size.h)),
                _ => None,
            })
            .collect();
        assert_eq!(words.len(), 3);
        for (key, (top, bottom)) in ["rail:r:a", "rail:r:b", "rail:r:c"].iter().zip(words) {
            let tile = rt.rect_of(key).expect(key);
            assert!(
                top >= tile.y && bottom <= tile.y + tile.h + 0.5,
                "{key} at {text_scale}: words {top}..{bottom} in {tile:?}"
            );
            if text_scale == 1.0 && *key != "rail:r:b" {
                assert_eq!((tile.w, tile.h), (56.0, 56.0), "square at normal size");
            }
        }
    }
}

#[test]
fn a_trace_keeps_its_durations_in_a_narrow_window_with_large_text() {
    // The narrowest bar for each size: a little room is left even at twice the size.
    for (text_scale, least) in [(1.0, 60.0), (1.5, 20.0), (2.0, 8.0)] {
        let mut rt = Runtime::new((), view_trace_waterfall, (400.0, 500.0), 1.0, false);
        rt.set_system(SystemSettings {
            text_scale,
            ..SystemSettings::default()
        });
        let bar = rt.rect_of("dev-trace:bar:root").expect("the bar");
        let end = rt.frame().cmds.iter().fold(0.0_f32, |end, cmd| match cmd {
            Cmd::Text { layout, origin, .. } => end.max(origin.x + layout.size.w),
            _ => end,
        });
        assert!(bar.w > least, "at {text_scale} the bar is {} px", bar.w);
        assert!(end <= 400.0, "at {text_scale} the text ends at {end}");
    }
}
