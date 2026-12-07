//! Motion & Primitives gallery page: CodeTabs, ExpandableToolbar, PopoverForm, CardStack,
//! OrbitDiagram, and DrilldownPanel.

use weft::{Align, Builtin, Cx, El, Point, ScrollState, Size, col, row, text};
use weft_kit::{
    AnimatedText, Button, ButtonSize, ButtonVariant, CardStack, CodeTabItem, CodeTabs,
    DrilldownAction, DrilldownPanel, DrilldownView, ExpandableToolbar, OrbitDiagram, OrbitNode,
    PopoverForm, PopoverFormOption, ScrollProgress, ScrollProgressEdge, StackCardItem, TextEffect,
    Tone, ToolbarSection,
};

use super::readout;
use crate::Kit;

fn drilldown_view_for(id: &str) -> (DrilldownView, usize) {
    match id {
        "security" => (
            DrilldownView::new(
                "security",
                "Security keys",
                "Hardware passkeys and hardware-backed signing policies.",
                [
                    DrilldownAction::new(
                        "passkey-mac",
                        "Touch ID Enclave",
                        "Active on MacBook Pro",
                        Builtin::KeyRound,
                        false,
                    ),
                    DrilldownAction::new(
                        "audit-log",
                        "Session audit policy",
                        "Require confirmation for remote pushes",
                        Builtin::Shield,
                        false,
                    ),
                ],
            ),
            1,
        ),
        "sync" => (
            DrilldownView::new(
                "sync",
                "Device sync",
                "End-to-end encrypted workspace preferences.",
                [
                    DrilldownAction::new(
                        "sync-now",
                        "Sync theme tokens now",
                        "Last synced 4m ago",
                        Builtin::RotateCcw,
                        false,
                    ),
                    DrilldownAction::new(
                        "sync-conflict",
                        "Conflict resolution",
                        "Prefer newest timestamp",
                        Builtin::GitFork,
                        false,
                    ),
                ],
            ),
            1,
        ),
        _ => (
            DrilldownView::new(
                "root",
                "Workspace settings",
                "Navigate nested panels with smooth spring transitions.",
                [
                    DrilldownAction::new(
                        "security",
                        "Security keys",
                        "Manage passkeys and signing rules",
                        Builtin::Shield,
                        true,
                    ),
                    DrilldownAction::new(
                        "sync",
                        "Device sync",
                        "Token and layout sync across machines",
                        Builtin::Globe,
                        true,
                    ),
                    DrilldownAction::new(
                        "export",
                        "Export snapshot bundle",
                        "Save light and dark verification artifacts",
                        Builtin::Folder,
                        false,
                    ),
                ],
            ),
            0,
        ),
    }
}

/// Builds the Motion & Primitives gallery page with single-layer section framing.
pub fn motion_kit(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();

    let section =
        |title: &str, subtitle: &str, body: El<Kit>| super::section(t, title, subtitle, body);

    let code_sec = section(
        "CodeTabs",
        "Multi-language syntax-highlighted snippet switcher with gliding spring tabs and copy state.",
        CodeTabs::new(
            "mk-code",
            [
                CodeTabItem::new(
                    "Rust",
                    "rust",
                    "use weft_kit::{ContextMeter, ContextSegment, Tone};\n\nlet meter = ContextMeter::new(\"ctx\", \"Atlas 4.5\", 128_000, [\n    ContextSegment::new(\"System\", 12_400, Tone::Accent),\n    ContextSegment::new(\"History\", 41_600, Tone::Warning),\n]);",
                ),
                CodeTabItem::new(
                    "Cargo",
                    "toml",
                    "[dependencies]\nweft = { path = \"core\" }\nweft-kit = { path = \"kit\" }\nweft-md = { path = \"md\" }",
                ),
                CodeTabItem::new(
                    "Shell",
                    "bash",
                    "cargo fmt --all\ncargo clippy -p weft-kit --all-targets -- -D warnings\ncargo test -p weft-kit --test scripts",
                ),
            ],
            s.mk_code_tab,
        )
        .copied(s.mk_code_copied)
        .on_select(|k: &mut Kit, _, idx| {
            k.mk_code_tab = idx;
            k.mk_code_copied = false;
            k.mk_note = format!("Switched code tab #{idx}");
        })
        .on_copy(|k: &mut Kit, _, _| {
            k.mk_code_copied = true;
            k.mk_note = "Copied active code snippet".into();
        })
        .build(cx),
    );

    let toolbar_sec = section(
        "ExpandableToolbar",
        "Compact pill toolbar that spring-expands into contextual action panels.",
        ExpandableToolbar::new(
            "mk-bar",
            [
                ToolbarSection::new(
                    "Search",
                    Builtin::Search,
                    "Jump directly to tokens, symbols, or open gallery pages.",
                    ["Find symbol", "Go to line", "Recent files"],
                ),
                ToolbarSection::new(
                    "Layout",
                    Builtin::Blocks,
                    "Adjust panel split direction and density scale.",
                    ["Split right", "Compact density", "Reset grid"],
                ),
                ToolbarSection::new(
                    "Share",
                    Builtin::Send,
                    "Export a verifiable link or snapshot package.",
                    ["Copy link", "Export PNG", "Open PR"],
                ),
            ],
            s.mk_toolbar_open,
        )
        .on_toggle(|k: &mut Kit, _, idx| {
            k.mk_toolbar_open = idx;
            k.mk_note = match idx {
                Some(i) => format!("Expanded toolbar section #{i}"),
                None => "Collapsed toolbar panel".into(),
            };
        })
        .on_action(|k: &mut Kit, _, lbl| {
            k.mk_note = format!("Toolbar action: {lbl}");
        })
        .build(cx),
    );

    let c = &t.colors;
    let form_option_label = match s.mk_form_option.as_str() {
        "issue" => "Report issue",
        "idea" => "Feature idea",
        _ => "Helpful",
    };
    let form_sec = section(
        "PopoverForm",
        "Spring-expanding inline form transitioning from trigger to open form to confirmation.",
        PopoverForm::new("mk-form", "Send feedback", s.mk_form_state)
            .title("Share quick feedback")
            .options(
                [
                    PopoverFormOption::new("helpful", "Helpful"),
                    PopoverFormOption::new("issue", "Report issue"),
                    PopoverFormOption::new("idea", "Feature idea"),
                ],
                Some(s.mk_form_option.clone()),
            )
            .body(
                col()
                    .w_full()
                    .pad_xy(10.0, 8.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(
                        text(
                            "Spring transitions feel crisp across both dark and light Zinc tokens.",
                        )
                        .font_size(12.0)
                        .color(c.text_body),
                    ),
            )
            .submit_label("Send")
            .submitted(
                format!("Feedback received ({form_option_label})"),
                Some("Saved to the release triage queue.".into()),
            )
            .reset_label("Send another")
            .on_state(|k: &mut Kit, _, st| {
                k.mk_form_state = st;
                k.mk_note = format!("Popover form state: {st:?}");
            })
            .on_option(|k: &mut Kit, _, id| {
                k.mk_note = format!("Selected option: {id}");
                k.mk_form_option = id;
            })
            .build(cx),
    );

    let stack_sec = section(
        "CardStack",
        "Layered depth-offset interactive card deck with click cycling and spring dot indicators.",
        CardStack::new(
            "mk-stack",
            [
                StackCardItem::new(
                    "Rendering",
                    "GPU-native vector paths",
                    "Every icon, ring, and curve rasterizes directly through the Metal and wgpu pipeline.",
                    "0 DOM nodes, 120 FPS",
                ),
                StackCardItem::new(
                    "Motion",
                    "Interruptible spring physics",
                    "Retargetable spring transitions settle smoothly and drop to 0 Hz when idle.",
                    "Zero polling timers",
                ),
                StackCardItem::new(
                    "Safety",
                    "Forbid unsafe Rust",
                    "All 160+ kit modules compile cleanly under #![forbid(unsafe_code)] and -D warnings.",
                    "Verified by CI scripts",
                ),
            ],
            s.mk_stack_idx,
        )
        .on_change(|k: &mut Kit, _, idx| {
            k.mk_stack_idx = idx;
            k.mk_note = format!("Active stack card #{}", idx + 1);
        })
        .build(cx),
    );

    let orbit_sec = section(
        "OrbitDiagram",
        "Concentric GPU vector orbital map highlighting connected services at 0 Hz idle CPU.",
        OrbitDiagram::new(
            "mk-orbit",
            "Weft",
            [
                OrbitNode::new(
                    "Metal GPU",
                    "Direct command buffer submission on macOS",
                    Builtin::Zap,
                    0,
                    270.0,
                ),
                OrbitNode::new(
                    "Layout",
                    "Single-pass flexbox solver with baseline alignment",
                    Builtin::Compass,
                    0,
                    30.0,
                ),
                OrbitNode::new(
                    "Themes",
                    "Zinc, Penta, and Classic token palettes",
                    Builtin::Sun,
                    0,
                    150.0,
                ),
                OrbitNode::new(
                    "Scripts",
                    "Headless snapshot and tree assertion runner",
                    Builtin::FlaskConical,
                    1,
                    330.0,
                ),
                OrbitNode::new(
                    "Agents",
                    "Streaming GenUI, plan review, and context meters",
                    Builtin::Bot,
                    1,
                    90.0,
                ),
                OrbitNode::new(
                    "Syntax",
                    "Pure-Rust highlighter for code tabs and diffs",
                    Builtin::CodeXml,
                    1,
                    210.0,
                ),
            ],
            s.mk_orbit_idx,
        )
        .on_select(|k: &mut Kit, _, idx| {
            k.mk_orbit_idx = idx;
            k.mk_note = format!("Focused orbit node #{idx}");
        })
        .build(cx),
    );

    let (drill_view, drill_depth) = drilldown_view_for(&s.mk_drilldown_view);
    let drill_sec = section(
        "DrilldownPanel",
        "Nested multi-view inline panel switcher with animated back navigation and depth tracking.",
        DrilldownPanel::new("mk-drill", drill_view, drill_depth)
            .on_back(|k: &mut Kit, _| {
                k.mk_drilldown_view = "root".into();
                k.mk_note = "Returned to root drilldown view".into();
            })
            .on_select(|k: &mut Kit, _, id| {
                if id == "security" || id == "sync" {
                    k.mk_drilldown_view = id.clone();
                    k.mk_note = format!("Opened nested view: {id}");
                } else {
                    k.mk_note = format!("Triggered panel item: {id}");
                }
            })
            .build(cx),
    );

    let anim_text_panel = super::panel(
        t,
        "AnimatedText (Blur, Split, Typewriter, Scramble)",
        "One-shot text reveals respecting reduced_motion and settling strictly to 0 Hz idle.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(
                        text("BLUR IN")
                            .font_size(10.0)
                            .weight(t.text.weight.semibold)
                            .color(t.colors.text_faint),
                    )
                    .child(
                        AnimatedText::new("mk-at-blur", "Retained vector craft at 120 Hz")
                            .effect(TextEffect::BlurIn)
                            .progress(s.mk_text_progress)
                            .trigger(s.mk_text_trigger)
                            .font_size(16.0)
                            .build(cx),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(
                        text("WORD SPLIT")
                            .font_size(10.0)
                            .weight(t.text.weight.semibold)
                            .color(t.colors.text_faint),
                    )
                    .child(
                        AnimatedText::new("mk-at-split", "Zero idle CPU between frames")
                            .effect(TextEffect::WordSplit)
                            .progress(s.mk_text_progress)
                            .trigger(s.mk_text_trigger)
                            .font_size(16.0)
                            .tone(Tone::Success)
                            .build(cx),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(
                        text("TYPEWRITER")
                            .font_size(10.0)
                            .weight(t.text.weight.semibold)
                            .color(t.colors.text_faint),
                    )
                    .child(
                        AnimatedText::new("mk-at-type", "cargo test -p weft-kit --locked")
                            .effect(TextEffect::Typewriter)
                            .progress(s.mk_text_progress)
                            .mono()
                            .font_size(14.0)
                            .build(cx),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(
                        text("SCRAMBLE DECODE")
                            .font_size(10.0)
                            .weight(t.text.weight.semibold)
                            .color(t.colors.text_faint),
                    )
                    .child(
                        AnimatedText::new("mk-at-scramble", "SIGNAL VERIFIED · 0 HZ IDLE")
                            .effect(TextEffect::Scramble)
                            .progress(s.mk_text_progress)
                            .tone(Tone::Accent)
                            .font_size(14.0)
                            .build(cx),
                    ),
            )
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        Button::new("mk-at-p50", "50%")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Outline)
                            .on_press(|k: &mut Kit, _| {
                                k.mk_text_progress = 0.50;
                                k.mk_note = "AnimatedText progress: 50%".into();
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new("mk-at-p100", "100%")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Outline)
                            .on_press(|k: &mut Kit, _| {
                                k.mk_text_progress = 1.0;
                                k.mk_note = "AnimatedText progress: 100%".into();
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new("mk-at-replay", "Replay")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_press(|k: &mut Kit, _| {
                                k.mk_text_trigger += 1;
                                k.mk_text_progress = 1.0;
                                k.mk_note = format!("Replayed text reveal #{}", k.mk_text_trigger);
                            })
                            .build(cx),
                    ),
            ),
    );

    let scroll_sim = ScrollState {
        offset: Point::new(0.0, s.mk_scroll_ratio * 1200.0),
        content: Size::new(600.0, 1600.0),
        viewport: Size::new(600.0, 400.0),
        at_end: s.mk_scroll_ratio >= 0.99,
    };
    let scroll_prog_panel = super::panel(
        t,
        "ScrollProgress (Edge Reading Bar)",
        "Thin top/side scroll indicator bound to ScrollState with section milestones and 0 Hz idle.",
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(
                        text("TOP EDGE · WITH MILESTONES & PERCENTAGE")
                            .font_size(10.0)
                            .weight(t.text.weight.semibold)
                            .color(t.colors.text_faint),
                    )
                    .child(
                        ScrollProgress::new("mk-sp-top", "Document scroll progress", scroll_sim)
                            .edge(ScrollProgressEdge::Top)
                            .thickness(5.0)
                            .milestones([0.25, 0.5, 0.75])
                            .show_percent(true)
                            .build(cx),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(6.0)
                            .child(
                                text("SUCCESS TONE · HAIRLINE")
                                    .font_size(10.0)
                                    .weight(t.text.weight.semibold)
                                    .color(t.colors.text_faint),
                            )
                            .child(
                                ScrollProgress::from_ratio(
                                    "mk-sp-thin",
                                    "Build log progress",
                                    (s.mk_scroll_ratio + 0.18).min(1.0),
                                )
                                .thickness(3.0)
                                .tone(Tone::Success)
                                .show_percent(true)
                                .build(cx),
                            ),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                text("SIDE")
                                    .font_size(10.0)
                                    .weight(t.text.weight.semibold)
                                    .color(t.colors.text_faint),
                            )
                            .child(
                                ScrollProgress::from_ratio(
                                    "mk-sp-side",
                                    "Vertical reading rail",
                                    s.mk_scroll_ratio,
                                )
                                .edge(ScrollProgressEdge::Right)
                                .thickness(4.0)
                                .length(64.0)
                                .tone(Tone::Warning)
                                .build(cx),
                            ),
                    ),
            )
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        Button::new("mk-sp-25", "25%")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Outline)
                            .on_press(|k: &mut Kit, _| {
                                k.mk_scroll_ratio = 0.25;
                                k.mk_note = "Scroll progress: 25%".into();
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new("mk-sp-62", "62%")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Outline)
                            .on_press(|k: &mut Kit, _| {
                                k.mk_scroll_ratio = 0.62;
                                k.mk_note = "Scroll progress: 62%".into();
                            })
                            .build(cx),
                    )
                    .child(
                        Button::new("mk-sp-100", "100%")
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Outline)
                            .on_press(|k: &mut Kit, _| {
                                k.mk_scroll_ratio = 1.0;
                                k.mk_note = "Scroll progress: 100%".into();
                            })
                            .build(cx),
                    ),
            ),
    );

    col()
        .key("mk-scroll")
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s5)
        .child(code_sec)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(toolbar_sec))
                .child(col().w(0.0).grow(1.0).child(form_sec)),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(stack_sec))
                .child(col().w(0.0).grow(1.0).child(drill_sec)),
        )
        .child(orbit_sec)
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(anim_text_panel))
                .child(col().w(0.0).grow(1.0).child(scroll_prog_panel)),
        )
        .child(readout(
            t,
            "mk-note",
            if s.mk_note.is_empty() {
                "Switch code tabs, expand the toolbar, cycle the card stack, or drill into the panel."
                    .into()
            } else {
                s.mk_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
