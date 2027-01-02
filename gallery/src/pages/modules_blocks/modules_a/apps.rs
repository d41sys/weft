//! App modules: Calendar, RichTextEditor, MediaLibrary, MediaUpload, Inspector, KanbanBoard,
//! Annunciator, ApiKeyManager and ModelSelector.

use weft::{Align, Cx, El, Picture, col, row};
use weft_kit::{
    AiModelSpec, AlarmFilter, AlarmList, AlarmMark, AlarmPriority, AlarmState, Annunciator,
    ApiKeyEntry, ApiKeyManager, Brand, Button, ButtonSize, ButtonVariant, Calendar, CalendarLabels,
    CalendarTime, CalendarView, DateValue, Inspector, InspectorRow, InspectorSection, IssueDetail,
    IssueDetailLabels, IssueItem, IssueList, IssueListLabels, IssuePriority, IssueState,
    KanbanBoard, KanbanCard, KanbanColumn, MediaAsset, MediaItem, MediaKind, MediaLibrary,
    MediaUpload, ModelSelector, RichAction, RichLayout, RichTextEditor, RichTextToolbar, Segmented,
    Slider, Switch, Tone, apply_kanban_move,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, MONTHS, WEEKDAYS, readout, stage_w};

/// A picture for the upload demo: one of the bundled map tiles.
pub fn tile_picture(i: usize) -> Picture {
    const TILES: [&[u8]; 4] = [
        include_bytes!("../../../../assets/osm/0-0-0.png"),
        include_bytes!("../../../../assets/osm/1-1-0.png"),
        include_bytes!("../../../../assets/osm/2-2-1.png"),
        include_bytes!("../../../../assets/osm/2-1-1.png"),
    ];
    Picture::from_bytes(TILES[i % TILES.len()])
}

fn labels() -> CalendarLabels {
    CalendarLabels::new(MONTHS, WEEKDAYS)
        .navigation("Previous", "Next")
        .today("Today")
        .calendar("Team calendar")
        .views(["Month", "Week", "Day", "Agenda"])
        .no_events("No events")
}

pub fn calendar(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let view = match m.calendar.view {
        CalendarView::Month => "Month",
        CalendarView::Week => "Week",
        CalendarView::Day => "Day",
        CalendarView::Agenda => "Agenda",
    };
    DocPage::of("calendar")
        .example(
            Example::new(
                "calendar-views",
                "Month, week, day and agenda",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        Calendar::new("calendar-main", &labels(), &m.calendar, |s: &mut App| {
                            &mut st(s).calendar
                        })
                        .today(DateValue::new(2026, 12, 8))
                        .now(CalendarTime::new(DateValue::new(2026, 12, 8), 10, 40))
                        // As wide as the page leaves it, up to 660 px: below 640 it narrows.
                        .size((cx.size().0 - 440.0).clamp(stage_w(cx, 320.0), 660.0), 480.0)
                        .hour_height(24.0)
                        .on_change(|s: &mut App, _, id| {
                            st(s).calendar_last = format!("Changed {id}")
                        })
                        .on_open(|s: &mut App, _, id| st(s).calendar_last = format!("Opened {id}"))
                        .build(cx),
                    )
                    .child(readout(cx, "calendar-last", format!("{view} view · {}", m.calendar_last))),
            )
            .description(
                "Events that overlap sit side by side; drag one to move it, or its end to resize it.",
            )
            .code(
                r#"let labels = CalendarLabels::new(MONTHS, WEEKDAYS)
    .navigation("Previous", "Next")
    .today("Today")
    .views(["Month", "Week", "Day", "Agenda"])
    .no_events("No events");
Calendar::new("calendar", &labels, &s.calendar, |s: &mut App| &mut s.calendar)
    .today(DateValue::new(2026, 12, 8))
    .now(CalendarTime::new(DateValue::new(2026, 12, 8), 10, 40))
    .size(660.0, 480.0)
    .on_change(|s: &mut App, _, id| s.changed = id)
    .on_open(|s: &mut App, _, id| s.opened = id)
    .build(cx)"#,
            )
            .note("CalendarModel keeps the view, the day it is about and the events; every word comes from CalendarLabels.")
            .note("An event over more days is one bar across them; the line in today's hours is the time it is now."),
        )
        .example(
            Example::new(
                "calendar-compact",
                "Narrow",
                Calendar::new("calendar-narrow", &labels(), &m.calendar, |s: &mut App| {
                    &mut st(s).calendar
                })
                .today(DateValue::new(2026, 12, 8))
                .now(CalendarTime::new(DateValue::new(2026, 12, 8), 10, 40))
                .size(stage_w(cx, 340.0), 560.0)
                .hour_height(24.0)
                .on_open(|s: &mut App, _, id| st(s).calendar_last = format!("Opened {id}"))
                .build(cx),
            )
            .description(
                "Below 640 px the month is a grid of days with a dot for each event, over the chosen day's list; the week shows three days.",
            )
            .code(
                r#"Calendar::new("calendar", &labels, &s.calendar, |s: &mut App| &mut s.calendar)
    .today(DateValue::new(2026, 12, 8))
    .now(CalendarTime::new(DateValue::new(2026, 12, 8), 10, 40))
    .size(340.0, 560.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn toolbar(key: &str, format: weft_kit::RichFormat) -> RichTextToolbar<App> {
    RichTextToolbar::new(key, "Formatting")
        .item(RichAction::Bold, "Bold")
        .item(RichAction::Italic, "Italic")
        .item(RichAction::Strike, "Strikethrough")
        .item(RichAction::Code, "Code")
        .item(RichAction::Link, "Link")
        .item(RichAction::Heading, "Heading")
        .item(RichAction::Quote, "Quote")
        .item(RichAction::List, "List")
        .format(format)
}

pub fn rich_text_editor(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let words = m.rich.text().split_whitespace().count();
    let t = cx.theme();
    DocPage::of("rich-text-editor")
        .example(
            Example::new(
                "rich-text-editor-switch",
                "Source and preview",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        RichTextEditor::new("rich-editor", "Release notes", &m.rich, |s: &mut App| {
                            &mut st(s).rich
                        })
                        .toolbar(toolbar("rich-editor:toolbar", m.rich.format()))
                        .layout(RichLayout::Switch {
                            label: "View".into(),
                            source: "Write".into(),
                            preview: "Preview".into(),
                        })
                        .placeholder("Write in Markdown…")
                        .min_rows(6)
                        .build(cx),
                    )
                    .child(readout(cx, "rich-text-editor-words", format!("{words} words"))),
            )
            .description("A toolbar over the Markdown source, with a switch to its preview.")
            .code(
                r#"RichTextEditor::new("editor", "Release notes", &s.rich, |s: &mut App| &mut s.rich)
    .toolbar(
        RichTextToolbar::new("editor:toolbar", "Formatting")
            .item(RichAction::Bold, "Bold")
            .item(RichAction::Italic, "Italic")
            .item(RichAction::Link, "Link")
            .format(s.rich.format()),
    )
    .layout(RichLayout::Switch { label: "View".into(), source: "Write".into(), preview: "Preview".into() })
    .placeholder("Write in Markdown…")
    .build(cx)

// once, in the window's shortcuts: Cmd+B, Cmd+I and Cmd+K
RichTextEditor::shortcuts(keys, "editor", |s: &mut App| &mut s.rich)"#,
            )
            .note("The button of a format that holds around the caret is lit."),
        )
        .example(
            Example::new(
                "rich-text-editor-split",
                "Split",
                RichTextEditor::new(
                    "rich-editor-split",
                    "Meeting notes",
                    &m.rich_split,
                    |s: &mut App| &mut st(s).rich_split,
                )
                .toolbar(
                    RichTextToolbar::new("rich-editor-split:toolbar", "Formatting")
                        .item(RichAction::Bold, "Bold")
                        .item(RichAction::Italic, "Italic")
                        .item(RichAction::Quote, "Quote")
                        .size(ButtonSize::XSmall)
                        .format(m.rich_split.format()),
                )
                .layout(RichLayout::Split)
                .min_rows(5)
                .build(cx),
            )
            .description("The source and the live preview side by side.")
            .code(
                r#"RichTextEditor::new("notes", "Meeting notes", &s.notes, |s: &mut App| &mut s.notes)
    .toolbar(RichTextToolbar::new("notes:toolbar", "Formatting")
        .item(RichAction::Bold, "Bold")
        .size(ButtonSize::XSmall))
    .layout(RichLayout::Split)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn assets() -> [MediaAsset; 6] {
    [
        MediaAsset::new("hero", "hero-banner.png", MediaKind::Image, "1.2 MB")
            .dimensions("2400 × 1200")
            .tone(Tone::Accent),
        MediaAsset::new("logo", "logo.svg", MediaKind::Image, "8 KB").dimensions("512 × 512"),
        MediaAsset::new("intro", "intro.mp4", MediaKind::Video, "48 MB")
            .dimensions("1920 × 1080")
            .tone(Tone::Warning),
        MediaAsset::new("jingle", "jingle.wav", MediaKind::Audio, "3.4 MB"),
        MediaAsset::new("brief", "brand-brief.pdf", MediaKind::Document, "640 KB"),
        MediaAsset::new("team", "team-photo.jpg", MediaKind::Image, "2.8 MB")
            .dimensions("3000 × 2000"),
    ]
}

pub fn media_library(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("media-library")
        .example(
            Example::new(
                "media-library-browse",
                "Browse, filter and select",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        MediaLibrary::new("media-library-main", "Assets", assets())
                            .query(m.media_query.clone())
                            .kind_filter(m.media_kind)
                            .view_mode(m.media_view)
                            .selected(m.media_selected.iter().cloned())
                            .uploading("launch-video.mov", 0.62)
                            .on_query(|s: &mut App, _, q| st(s).media_query = q)
                            .on_kind(|s: &mut App, _, k| st(s).media_kind = k)
                            .on_view_mode(|s: &mut App, _, v| st(s).media_view = v)
                            .on_toggle_select(|s: &mut App, _, id| {
                                let sel = &mut st(s).media_selected;
                                if let Some(i) = sel.iter().position(|x| *x == id) {
                                    sel.remove(i);
                                } else {
                                    sel.push(id);
                                }
                            })
                            .on_clear_selection(|s: &mut App, _| st(s).media_selected.clear())
                            .build(cx),
                    )
                    .child(readout(
                        cx,
                        "media-library-selected",
                        format!("{} selected", m.media_selected.len()),
                    )),
            )
            .description(
                "Search, kind pills, a grid or a list, multi-select and an upload in progress.",
            )
            .code(
                r#"MediaLibrary::new("library", "Assets", assets)
    .query(s.query.clone())
    .kind_filter(s.kind)
    .view_mode(s.view)
    .selected(s.selected.iter().cloned())
    .uploading("launch-video.mov", 0.62)
    .on_query(|s: &mut App, _, q| s.query = q)
    .on_kind(|s: &mut App, _, k| s.kind = k)
    .on_view_mode(|s: &mut App, _, v| s.view = v)
    .on_toggle_select(|s: &mut App, _, id| s.toggle(id))
    .on_clear_selection(|s: &mut App, _| s.selected.clear())
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn media_upload(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("media-upload")
        .example(
            Example::new(
                "media-upload-grid",
                "Drop zone and grid",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        MediaUpload::new("media-upload-main", "Photos", &m.upload, |s: &mut App| {
                            &mut st(s).upload
                        })
                        .hint("Drop images here, or")
                        .browse_label("Browse files")
                        .columns(4)
                        .aspect_ratio(1.0)
                        .on_browse(|s: &mut App, _| {
                            let m = st(s);
                            let n = m.upload_next;
                            m.upload_next += 1;
                            let id = format!("tile-{n}");
                            m.upload.add(MediaItem::new(
                                id.clone(),
                                format!("tile-{n}.png"),
                                tile_picture(n),
                            ));
                            m.upload.set_progress(&id, 0.4);
                        })
                        .on_remove(
                            |name| format!("Remove {name}"),
                            |_: &mut App, _, _| {},
                        )
                        .on_move(|_: &mut App, _| {})
                        .build(cx),
                    )
                    .child(readout(cx, "media-upload-count", format!("{} images", m.upload.items.len()))),
            )
            .description("Files dragged over the zone light it; each thumbnail shows its upload and can be removed.")
            .code(
                r#"MediaUpload::new("upload", "Photos", &s.upload, |s: &mut App| &mut s.upload)
    .hint("Drop images here, or")
    .browse_label("Browse files")
    .columns(4)
    .on_files(|s: &mut App, _, paths| s.start_upload(paths))
    .on_browse(|s: &mut App, a| a.open_file_dialog(…))
    .on_remove(|name| format!("Remove {name}"), |s: &mut App, _, item| s.cancel(item.id))
    .on_move(|s: &mut App, _| s.reordered = true)
    .build(cx)"#,
            )
            .note("Here Browse adds one of the bundled tiles at 40 % so the progress bar shows.")
            .note("With on_move the thumbnails reorder by drag; Delete removes the focused one."),
        )
        .build(s, cx)
}

pub fn inspector(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let open = |id: &str| !m.inspector_closed.iter().any(|x| x == id);
    let opacity = m.opacity.value();
    DocPage::of("inspector")
        .example(
            Example::new(
                "inspector-layer",
                "Layer properties",
                Inspector::new("inspector-main", "Layer", m.inspector_filter.clone())
                    .on_filter(|s: &mut App, _, q| st(s).inspector_filter = q)
                    .on_toggle_section(|s: &mut App, _, id| {
                        let closed = &mut st(s).inspector_closed;
                        if let Some(i) = closed.iter().position(|x| *x == id) {
                            closed.remove(i);
                        } else {
                            closed.push(id);
                        }
                    })
                    .on_reset_all(|s: &mut App, _| {
                        let m = st(s);
                        m.opacity.set(1.0);
                        m.visible = true;
                        m.blend = 0;
                    })
                    .section(InspectorSection::new(
                        "appearance",
                        "Appearance",
                        open("appearance"),
                        [
                            InspectorRow::new(
                                "Opacity",
                                Slider::new("inspector-opacity", "Opacity")
                                    .range(0.0, 1.0)
                                    .step(0.05)
                                    .value(opacity)
                                    .dragging(m.opacity.is_dragging())
                                    .value_text(format!("{:.0} %", opacity * 100.0))
                                    .on_event(|s: &mut App, _, ev| st(s).opacity.apply(ev))
                                    .build(cx)
                                    .w_full(),
                            )
                            .resettable((opacity - 1.0).abs() > 0.001, |s: &mut App, _| {
                                st(s).opacity.set(1.0)
                            }),
                            InspectorRow::new(
                                "Blend",
                                Segmented::new(
                                    "inspector-blend",
                                    "Blend",
                                    ["Normal", "Multiply", "Screen"],
                                )
                                .size(ButtonSize::XSmall)
                                .selected(Some(m.blend))
                                .on_select(|s: &mut App, _, i| st(s).blend = i)
                                .build(cx),
                            )
                            .resettable(m.blend != 0, |s: &mut App, _| st(s).blend = 0),
                        ],
                    ))
                    .section(InspectorSection::new(
                        "layer",
                        "Layer",
                        open("layer"),
                        [InspectorRow::new(
                            "Visible",
                            Switch::new("inspector-visible", "Visible")
                                .hide_label()
                                .on(m.visible)
                                .on_change(|s: &mut App, _, on| st(s).visible = on)
                                .build(cx),
                        )
                        .resettable(!m.visible, |s: &mut App, _| st(s).visible = true)],
                    ))
                    .build(cx)
                    .w(stage_w(cx, 440.0)),
            )
            .description(
                "A filter over the rows, sections that fold, a dot on changed rows and a reset per row.",
            )
            .code(
                r#"Inspector::new("inspector", "Layer", s.filter.clone())
    .on_filter(|s: &mut App, _, q| s.filter = q)
    .on_toggle_section(|s: &mut App, _, id| s.toggle(id))
    .on_reset_all(|s: &mut App, _| s.reset())
    .section(InspectorSection::new("appearance", "Appearance", s.open, [
        InspectorRow::new("Opacity", Slider::new("opacity", "Opacity").value(s.opacity).build(cx))
            .resettable(s.opacity != 1.0, |s: &mut App, _| s.opacity = 1.0),
    ]))
    .build(cx)"#,
            )
            .note("Each row's control is any kit control; resettable shows the dot and the reset button."),
        )
        .build(s, cx)
}

/// The columns the Kanban page starts with.
pub fn kanban_columns() -> Vec<KanbanColumn> {
    vec![
        KanbanColumn::new(
            "todo",
            "To do",
            Tone::Neutral,
            [
                KanbanCard::new("k1", "Write the map page")
                    .tag("Docs", Tone::Accent)
                    .assignee("AL"),
                KanbanCard::new("k2", "Fix the gutter width").tag("Bug", Tone::Danger),
            ],
        ),
        KanbanColumn::new(
            "doing",
            "In progress",
            Tone::Accent,
            [
                KanbanCard::new("k3", "Portable goldens")
                    .tag("CI", Tone::Warning)
                    .assignee("ZS"),
                KanbanCard::new("k5", "Tile fade-in").assignee("AL"),
            ],
        )
        .limit(2),
        KanbanColumn::new(
            "done",
            "Done",
            Tone::Success,
            [KanbanCard::new("k4", "Catalog tests").assignee("AT")],
        ),
    ]
}

pub fn kanban_board(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("kanban-board")
        .example(
            Example::new(
                "kanban-board-flow",
                "Workflow",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        KanbanBoard::new("kanban-board-main", m.kanban.iter().cloned())
                            .label("Release board")
                            .empty_label("Drop a card here")
                            .card_hint("Alt and the arrow keys move the card")
                            .on_move(|s: &mut App, _, mv| {
                                let m = st(s);
                                if apply_kanban_move(&mut m.kanban, &mv) {
                                    m.kanban_last = format!(
                                        "Moved {} to {}, place {}",
                                        mv.card_id,
                                        m.kanban[mv.to_col].title,
                                        mv.to_index + 1
                                    );
                                }
                            })
                            .add_card("Add card", |s: &mut App, _, col| {
                                let m = st(s);
                                let n = m.kanban.iter().map(|c| c.cards.len()).sum::<usize>() + 1;
                                let id = format!("n{n}");
                                m.kanban_last = format!("Added {id} to {}", m.kanban[col].title);
                                m.kanban[col].cards.push(KanbanCard::new(id, "New card"));
                            })
                            .build(cx),
                    )
                    .child(readout(cx, "kanban-board-last", &m.kanban_last)),
            )
            .description(
                "Drag a card within a column or to another: it lifts, and a gap opens where it would land. Alt with the arrows moves the focused card.",
            )
            .code(
                r#"KanbanBoard::new("board", [
    KanbanColumn::new("todo", "To do", Tone::Neutral, [
        KanbanCard::new("k1", "Write the map page").tag("Docs", Tone::Accent).assignee("AL"),
    ]),
    KanbanColumn::new("doing", "In progress", Tone::Accent, []).limit(2),
    KanbanColumn::new("done", "Done", Tone::Success, []),
])
.label("Release board")
.empty_label("Drop a card here")
.card_hint("Alt and the arrow keys move the card")
.on_move(|s: &mut App, _, mv| { apply_kanban_move(&mut s.columns, &mv); })
.add_card("Add card", |s: &mut App, _, col| s.columns[col].cards.push(s.new_card()))
.build(cx)"#,
            )
            .note("The board only asks; the app moves the card in its own columns, with apply_kanban_move or its own code.")
            .note("A column with a limit reads cards / limit, in the warning tone when full and the danger tone past it.")
            .note("Alt with Up or Down moves the focused card in its column; Alt with Left or Right takes it to the column beside (mirrored right to left)."),
        )
        .example(
            Example::new(
                "kanban-issue-tracker",
                "IssueList & IssueDetail — project planning",
                {
                    let selected_issue = m
                        .issue_selected
                        .as_deref()
                        .and_then(|id| m.issues.iter().find(|it| it.id == id))
                        .or_else(|| m.issues.first())
                        .cloned();
                    let list = IssueList::new(
                        "kanban-issues-list",
                        IssueListLabels {
                            region: "Sprint issues".into(),
                            heading: "Sprint 14 backlog".into(),
                            new_issue: "New issue".into(),
                        },
                        m.issues.iter().cloned(),
                    )
                    .selected(m.issue_selected.clone())
                    .on_select(|s: &mut App, _, id| st(s).issue_selected = Some(id))
                    .on_create(|s: &mut App, _| {
                        let m = st(s);
                        let n = 530 + m.issues.len();
                        let id = format!("WFT-{n}");
                        m.issues.push(
                            IssueItem::new(id.clone(), "New sprint planning task")
                                .state(IssueState::Todo)
                                .priority(IssuePriority::Medium)
                                .milestone("Sprint 14")
                                .estimate("2pt")
                                .label("planning", Tone::Accent),
                        );
                        m.issue_selected = Some(id);
                    })
                    .build(cx);
                    let mut layout = col().w_full().gap(t.spacing.s3).child(list);
                    if let Some(issue) = selected_issue {
                        let sel_id = issue.id.clone();
                        layout = layout.child(
                            IssueDetail::new(
                                "kanban-issue-detail",
                                issue,
                                IssueDetailLabels {
                                    region: "Selected issue detail".into(),
                                    status: "Workflow".into(),
                                    priority: "Priority".into(),
                                    assignee: "Assignee".into(),
                                    milestone: "Milestone".into(),
                                    estimate: "Estimate".into(),
                                },
                                [
                                    (IssueState::Todo, "Todo".into()),
                                    (IssueState::InProgress, "In progress".into()),
                                    (IssueState::InReview, "In review".into()),
                                    (IssueState::Done, "Done".into()),
                                ],
                            )
                            .on_state_change(move |s: &mut App, _, next| {
                                if let Some(it) = st(s).issues.iter_mut().find(|x| x.id == sel_id) {
                                    it.state = next;
                                }
                            })
                            .build(cx),
                        );
                    }
                    layout
                },
            )
            .description("Compact issue planning list paired with an interactive detail inspector for priority, milestone, estimate, and one-click workflow transitions.")
            .code(
                r#"IssueList::new("sprint-issues", list_labels, s.issues.iter().cloned())
    .selected(s.selected.clone())
    .on_select(|s: &mut App, _, id| s.selected = Some(id))
    .build(cx)
// Pair with IssueDetail for workflow transitions & metadata inspection"#,
            ),
        )
        .build(s, cx)
}

pub fn annunciator(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let ack = |s: &mut App, id: &str| {
        if let Some(a) = st(s).alarms.iter_mut().find(|a| a.id == id) {
            a.state = match a.state {
                AlarmState::ActiveUnack => AlarmState::ActiveAck,
                AlarmState::ClearedUnseen => AlarmState::Normal,
                other => other,
            };
        }
    };
    let waiting = m
        .alarms
        .iter()
        .filter(|a| matches!(a.state, AlarmState::ActiveUnack | AlarmState::ClearedUnseen))
        .count();
    DocPage::of("annunciator")
        .example(
            Example::new(
                "annunciator-panel",
                "Annunciator",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        Annunciator::new("annunciator-main", "Plant alarms", m.alarms.iter().cloned())
                            .columns(4)
                            .on_acknowledge(move |s: &mut App, _, id| ack(s, &id))
                            .build(cx),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(readout(cx, "annunciator-waiting", format!("{waiting} waiting")))
                            .child(
                                Button::new("annunciator-reset", "Raise them again")
                                    .variant(ButtonVariant::Ghost)
                                    .size(ButtonSize::Small)
                                    .on_press(|s: &mut App, _| {
                                        st(s).alarms = super::ModulesAState::default().alarms
                                    })
                                    .build(cx),
                            ),
                    ),
            )
            .description("A tile per point in fixed order; a waiting tile is pressed to acknowledge it.")
            .code(
                r#"Annunciator::new("panel", "Plant alarms", s.alarms.iter().cloned())
    .columns(4)
    .on_acknowledge(|s: &mut App, _, id| s.acknowledge(&id))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "annunciator-list",
                "AlarmList",
                AlarmList::new("annunciator-alarms", "Alarm list", m.alarms.iter().cloned())
                    .filter(m.alarm_filter)
                    .on_filter(|s: &mut App, _, f| st(s).alarm_filter = f)
                    .on_acknowledge(move |s: &mut App, _, id| ack(s, &id))
                    .on_acknowledge_all(|s: &mut App, _| {
                        let ids: Vec<String> = st(s).alarms.iter().map(|a| a.id.clone()).collect();
                        for id in ids {
                            if let Some(a) = st(s).alarms.iter_mut().find(|a| a.id == id) {
                                a.state = match a.state {
                                    AlarmState::ActiveUnack => AlarmState::ActiveAck,
                                    AlarmState::ClearedUnseen => AlarmState::Normal,
                                    other => other,
                                };
                            }
                        }
                    })
                    .build(cx),
            )
            .description("The same alarms as a table: most urgent first, with filters and Acknowledge all.")
            .code(
                r#"AlarmList::new("list", "Alarm list", s.alarms.iter().cloned())
    .filter(s.filter)
    .on_filter(|s: &mut App, _, f| s.filter = f)
    .on_acknowledge(|s: &mut App, _, id| s.acknowledge(&id))
    .on_acknowledge_all(|s: &mut App, _| s.acknowledge_all())
    .build(cx)"#,
            )
            .note(format!(
                "Filters: {}, {} and one per priority.",
                AlarmFilter::All.label(),
                AlarmFilter::Waiting.label()
            )),
        )
        .example(
            Example::new(
                "annunciator-marks",
                "AlarmMark",
                col().gap(t.spacing.s2).children(
                    [
                        AlarmPriority::Emergency,
                        AlarmPriority::High,
                        AlarmPriority::Medium,
                        AlarmPriority::Low,
                    ]
                    .into_iter()
                    .map(|p| {
                        row().align(Align::Center).gap(t.spacing.s3).children(
                            [
                                AlarmState::ActiveUnack,
                                AlarmState::ActiveAck,
                                AlarmState::ClearedUnseen,
                                AlarmState::Normal,
                            ]
                            .into_iter()
                            .map(move |state| AlarmMark::new(p, state).size(20.0).build(cx)),
                        )
                    }),
                ),
            )
            .description(
                "Shape says the priority and fill says the state, so a mark reads without colour.",
            )
            .code(r#"AlarmMark::new(AlarmPriority::High, AlarmState::ActiveUnack).size(20.0).build(cx)"#)
            .note("Rows: emergency, high, medium, low. Columns: unacknowledged, acknowledged, cleared unseen, normal."),
        )
        .build(s, cx)
}

pub fn api_key_manager(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    DocPage::of("api-key-manager")
        .example(
            Example::new(
                "api-key-manager-keys",
                "Keys",
                ApiKeyManager::new("api-key-manager-main", m.api_keys.iter().cloned())
                    .copied_id(m.api_copied.clone())
                    .on_toggle_reveal(|s: &mut App, _, id| {
                        if let Some(k) = st(s).api_keys.iter_mut().find(|k| k.id == id) {
                            k.revealed = !k.revealed;
                        }
                    })
                    .on_copy(|s: &mut App, _, id| st(s).api_copied = Some(id))
                    .on_revoke(|s: &mut App, _, id| st(s).api_keys.retain(|k| k.id != id))
                    .on_create(|s: &mut App, _| {
                        let m = st(s);
                        m.api_created += 1;
                        let n = m.api_created;
                        m.api_keys.push(ApiKeyEntry::new(
                            format!("new-{n}"),
                            format!("New key {n}"),
                            format!("sk-live-new{n:04}c0ffee"),
                            "Read only",
                            "Never",
                        ));
                    })
                    .build(cx),
            )
            .description(
                "Masked secrets with reveal, copy, scope badges, revoke and a new-key button.",
            )
            .code(
                r#"ApiKeyManager::new("keys", s.keys.iter().cloned())
    .copied_id(s.copied.clone())
    .on_toggle_reveal(|s: &mut App, _, id| s.toggle_reveal(&id))
    .on_copy(|s: &mut App, _, id| s.copied = Some(id))
    .on_revoke(|s: &mut App, _, id| s.keys.retain(|k| k.id != id))
    .on_create(|s: &mut App, _| s.create_key())
    .build(cx)"#,
            )
            .note(
                "The app keeps the keys and their revealed state; the manager only shows and asks.",
            ),
        )
        .build(s, cx)
}

pub fn model_selector(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("model-selector")
        .example(
            Example::new(
                "model-selector-pick",
                "Pick a model",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        ModelSelector::new(
                            "model-selector-main",
                            [
                                AiModelSpec::new(
                                    "opus",
                                    "Opus",
                                    "Anthropic",
                                    "200K context",
                                    ["Reasoning", "Vision"],
                                    Tone::Accent,
                                )
                                .mark(Brand::Anthropic),
                                AiModelSpec::new(
                                    "gpt",
                                    "GPT",
                                    "OpenAI",
                                    "128K context",
                                    ["Vision", "Tools"],
                                    Tone::Success,
                                )
                                .mark(Brand::OpenAi),
                                AiModelSpec::new(
                                    "gemini",
                                    "Gemini Pro",
                                    "Google",
                                    "1M context",
                                    ["Long context"],
                                    Tone::Accent,
                                )
                                .mark(Brand::GoogleGemini),
                                AiModelSpec::new(
                                    "mistral",
                                    "Mistral Large",
                                    "Mistral",
                                    "128K context",
                                    ["Tools"],
                                    Tone::Warning,
                                )
                                .mark(Brand::MistralAi),
                                AiModelSpec::new(
                                    "local",
                                    "Llama 8B",
                                    "Local",
                                    "8K context",
                                    ["Offline"],
                                    Tone::Neutral,
                                )
                                .mark(Brand::Ollama),
                                AiModelSpec::new(
                                    "custom",
                                    "House model",
                                    "Self-hosted",
                                    "32K context",
                                    ["Private"],
                                    Tone::Neutral,
                                ),
                            ],
                            m.model.clone(),
                        )
                        .on_select(|s: &mut App, _, id| st(s).model = id)
                        .build(cx),
                    )
                    .child(readout(cx, "model-selector-chosen", format!("Model: {}", m.model))),
            )
            .description("Each model shows its maker's mark on a neutral tile, the context window and capability chips; a model with no mark keeps a generic picture.")
            .code(
                r#"ModelSelector::new("models", [
    AiModelSpec::new("opus", "Opus", "Anthropic", "200K context", ["Reasoning", "Vision"], Tone::Accent)
        .mark(Brand::Anthropic),
    AiModelSpec::new("local", "Llama 8B", "Local", "8K context", ["Offline"], Tone::Neutral)
        .mark(Brand::Ollama),
], s.model.clone())
.on_select(|s: &mut App, _, id| s.model = id)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "model-selector-menu",
                "For a composer",
                ModelSelector::new(
                    "model-menu",
                    [
                        AiModelSpec::new("swift", "Swift", "Quick answers", "", [""; 0], Tone::Accent),
                        AiModelSpec::new(
                            "deep",
                            "Deep",
                            "Longer reasoning for hard work",
                            "",
                            [""; 0],
                            Tone::Accent,
                        )
                        .badge("New"),
                        AiModelSpec::new("opus", "Opus", "Anthropic", "200K", [""; 0], Tone::Accent)
                            .mark(Brand::Anthropic),
                    ],
                    m.model.clone(),
                )
                .menu("Model", &m.model_menu, |s: &mut App| &mut st(s).model_menu)
                .on_select(|s: &mut App, _, id| st(s).model = id)
                .build(cx),
            )
            .description("The model in use as a small button that opens the list; the arrows walk it and Escape closes it.")
            .code(
                r#"ModelSelector::new("model", models, s.model.clone())
    .menu("Model", &s.menu, |s: &mut App| &mut s.menu)
    .on_select(|s: &mut App, _, id| s.model = id)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
