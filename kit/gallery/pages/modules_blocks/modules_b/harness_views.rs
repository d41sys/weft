//! Harness telemetry, attachment cards, virtualized catalog picker, preferences tree,
//! annotated image overlay, and document comments workspace pages.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, Picture, row, wrap_row};
use weft_kit::{
    AnnotatedImage, AnnotatedImageLabels, Attachment, AttachmentCard, AttachmentCardLabels,
    AttachmentState, Button, ButtonSize, ButtonVariant, CatalogEntry, CatalogGroup, CatalogPicker,
    CatalogPickerLabels, CatalogPickerModel, CatalogScope, CommentEntry, CommentThreadLabels,
    DocCommentsLabels, DocCommentsView, DocThread, EffortIndicator, EffortLabels, EffortLevel,
    ElapsedFormat, ElapsedLabels, ElapsedTimer, ImageAnnotation, PrefsNode, PrefsSection,
    PrefsTree, PrefsTreeLabels, PrefsValue, RateCounter, ReactionItem, StatusBar, StatusBarItem,
    Tone,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout, stack};

/// Interactive state for the harness views pages (`App::modules_blocks.modules_b.harness`).
pub struct HarnessState {
    // Agent telemetry
    pub effort: EffortLevel,
    pub timer_secs: f64,
    pub timer_live: bool,
    pub rate_tps: f64,
    pub telemetry_note: String,
    // Attachments
    pub attachment_note: String,
    pub attachment_retrying: bool,
    pub attachment_removed: bool,
    pub sample_pic: Picture,
    // Catalog picker
    pub picker_model: CatalogPickerModel,
    pub picker_note: String,
    // Prefs tree
    pub prefs_sections: Vec<PrefsSection>,
    pub prefs_collapsed: BTreeSet<String>,
    pub prefs_active: Option<String>,
    pub prefs_query: String,
    pub prefs_note: String,
    // Annotated image
    pub annotations: Vec<ImageAnnotation>,
    pub show_annotations: bool,
    pub selected_ann: Option<usize>,
    pub ann_note: String,
    // Doc comments
    pub doc_markdown: String,
    pub doc_editing: bool,
    pub doc_heading: String,
    pub doc_threads: Vec<DocThread>,
    pub doc_note: String,
}

impl Default for HarnessState {
    fn default() -> HarnessState {
        let mut picker_model = CatalogPickerModel::new();
        picker_model.select(Some("model-fast".into()));

        HarnessState {
            effort: EffortLevel::High,
            timer_secs: 94.0,
            timer_live: false,
            rate_tps: 68.4,
            telemetry_note: "Effort: High".into(),
            attachment_note: "Ready".into(),
            attachment_retrying: false,
            attachment_removed: false,
            sample_pic: Picture::from_bytes(
                include_bytes!("../../../../../gallery/assets/swatch.png").to_vec(),
            ),
            picker_model,
            picker_note: "Selected: model-fast".into(),
            prefs_sections: default_prefs_sections(),
            prefs_collapsed: BTreeSet::new(),
            prefs_active: Some("auto-save".into()),
            prefs_query: String::new(),
            prefs_note: "Ready".into(),
            annotations: default_annotations(),
            show_annotations: true,
            selected_ann: Some(6),
            ann_note: "8 annotations".into(),
            doc_markdown: DEFAULT_DOC.into(),
            doc_editing: false,
            doc_heading: String::new(),
            doc_threads: default_doc_threads(),
            doc_note: "Preview mode".into(),
        }
    }
}

fn hv(s: &mut App) -> &mut HarnessState {
    &mut st(s).harness
}

fn effort_labels() -> EffortLabels {
    EffortLabels::new(
        "Reasoning effort",
        [
            "Off".into(),
            "Minimal".into(),
            "Low".into(),
            "Normal".into(),
            "Medium".into(),
            "High".into(),
            "Very high".into(),
            "Max".into(),
            "Adaptive".into(),
        ],
    )
}

fn elapsed_labels() -> ElapsedLabels {
    ElapsedLabels {
        name: "Elapsed duration".into(),
        seconds: "s".into(),
        minutes: "m".into(),
        hours: "h".into(),
        negative_prefix: "-".into(),
    }
}

fn attachment_labels() -> AttachmentCardLabels {
    AttachmentCardLabels {
        remove: "Remove attachment".into(),
        preview: "Preview attachment".into(),
        retry: "Retry upload".into(),
        uploading: "Upload progress".into(),
        ..AttachmentCardLabels::default()
    }
    .with_units("B", "KB", "MB", "GB")
}

fn default_prefs_sections() -> Vec<PrefsSection> {
    vec![
        PrefsSection::new(
            "general",
            "Workspace",
            [
                PrefsNode::new("auto-save", "Auto-save drafts", PrefsValue::Toggle(true))
                    .description("Persist unsaved buffers every few seconds."),
                PrefsNode::new(
                    "density",
                    "Interface density",
                    PrefsValue::Choice {
                        selected: "compact".into(),
                        options: vec![
                            ("compact".into(), "Compact".into()),
                            ("regular".into(), "Regular".into()),
                            ("spacious".into(), "Spacious".into()),
                        ],
                    },
                )
                .modified(true),
                PrefsNode::new(
                    "channels",
                    "Diagnostics channels",
                    PrefsValue::MultiChoice {
                        selected: vec!["perf".into(), "a11y".into()],
                        options: vec![
                            ("perf".into(), "Perf".into()),
                            ("a11y".into(), "Accessibility".into()),
                            ("net".into(), "Network".into()),
                        ],
                    },
                ),
            ],
        )
        .icon(Builtin::Settings),
        PrefsSection::new(
            "runtime",
            "Execution limits",
            [
                PrefsNode::new(
                    "workspace-name",
                    "Workspace alias",
                    PrefsValue::Text {
                        value: "weft-studio".into(),
                        placeholder: "Enter alias".into(),
                    },
                ),
                PrefsNode::new(
                    "max-workers",
                    "Parallel workers",
                    PrefsValue::Number {
                        value: 4.0,
                        min: 1.0,
                        max: 16.0,
                        step: 1.0,
                        unit: "threads".into(),
                    },
                )
                .description("Upper limit on concurrent background jobs."),
            ],
        )
        .icon(Builtin::Sliders),
    ]
}

fn default_annotations() -> Vec<ImageAnnotation> {
    vec![
        ImageAnnotation::Pen {
            points: vec![(0.08, 0.22), (0.14, 0.18), (0.21, 0.24), (0.28, 0.16)],
            tone: Tone::Accent,
            stroke: 2.5,
        },
        ImageAnnotation::Marker {
            points: vec![(0.10, 0.42), (0.36, 0.42)],
            tone: Tone::Warning,
            stroke: 12.0,
        },
        ImageAnnotation::Box {
            x: 0.44,
            y: 0.16,
            w: 0.34,
            h: 0.28,
            tone: Tone::Success,
            stroke: 2.0,
        },
        ImageAnnotation::Ellipse {
            cx: 0.24,
            cy: 0.72,
            rx: 0.14,
            ry: 0.11,
            tone: Tone::Accent,
            stroke: 2.0,
        },
        ImageAnnotation::Arrow {
            from: (0.40, 0.72),
            to: (0.58, 0.46),
            tone: Tone::Danger,
            stroke: 2.2,
        },
        ImageAnnotation::Redact {
            x: 0.64,
            y: 0.68,
            w: 0.26,
            h: 0.14,
        },
        ImageAnnotation::Step {
            x: 0.44,
            y: 0.16,
            number: 1,
            tone: Tone::Accent,
        },
        ImageAnnotation::Text {
            x: 0.56,
            y: 0.50,
            body: "Check contrast".into(),
            tone: Tone::Warning,
        },
    ]
}

const DEFAULT_DOC: &str = "\
# Frame Scheduler Design

## Overview

The scheduler keeps frame work predictable across light and dark themes.

## Bounds and Safety

Untrusted inputs are checked before allocation so view updates never stall.

## Verification

Run automated layout checks and inspect rendered frames at narrow and wide sizes.
";

fn default_doc_threads() -> Vec<DocThread> {
    vec![
        DocThread::new(
            "th-1",
            "overview",
            [
                CommentEntry::new(
                    "Nora",
                    "6m ago",
                    "Should we document the target 120 Hz budget here?",
                    Tone::Accent,
                ),
                CommentEntry::new(
                    "Sam",
                    "2m ago",
                    "Yes — added a note under Bounds and Safety.",
                    Tone::Success,
                ),
            ],
        )
        .quote("keeps frame work predictable")
        .reactions([
            ReactionItem::new("check", "Approve", Builtin::Check, 2, true).tone(Tone::Success),
            ReactionItem::new("spark", "Nice", Builtin::Sparkle, 1, false).tone(Tone::Accent),
        ]),
        DocThread::new(
            "th-2",
            "verification",
            [CommentEntry::new(
                "Tariq",
                "1m ago",
                "Verify both 640px and 1100px viewports.",
                Tone::Warning,
            )],
        )
        .quote("narrow and wide sizes"),
    ]
}

// ---------------------------------------------------------------------------
// 1. AgentTelemetry page (EffortIndicator, ElapsedTimer, RateCounter + StatusBar upgrades)
// ---------------------------------------------------------------------------

pub fn agent_telemetry(s: &App, cx: &Cx) -> El<App> {
    let h = &s.modules_blocks.modules_b.harness;
    let labels = effort_labels();
    let e_labels = elapsed_labels();

    let effort_selector = EffortIndicator::new("at-effort", h.effort, labels.clone())
        .selector(true)
        .on_change(|s: &mut App, _, lvl| {
            let st = hv(s);
            st.effort = lvl;
            st.telemetry_note = format!("Effort: {}", effort_labels().label_for(lvl));
        })
        .build(cx);

    let timers_and_rate = wrap_row()
        .w_full()
        .align(Align::Center)
        .gap(16.0)
        .child(
            ElapsedTimer::new("at-timer-live", h.timer_secs, e_labels.clone())
                .format(ElapsedFormat::Short)
                .live(h.timer_live)
                .build(cx),
        )
        .child(
            ElapsedTimer::new("at-timer-clock", h.timer_secs, e_labels.clone())
                .format(ElapsedFormat::Clock)
                .live(false)
                .build(cx),
        )
        .child(
            ElapsedTimer::new("at-timer-countdown", -18.0, e_labels)
                .format(ElapsedFormat::Clock)
                .build(cx),
        )
        .child(
            RateCounter::new("at-rate", h.rate_tps, "tok/s")
                .label("Throughput")
                .decimals(1)
                .tone(Tone::Accent)
                .trend(Some(4.2))
                .build(cx),
        )
        .child(
            Button::new(
                "at-toggle-live",
                if h.timer_live {
                    "Stop timer"
                } else {
                    "Start live"
                },
            )
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::XSmall)
            .on_press(|s: &mut App, _| {
                let st = hv(s);
                st.timer_live = !st.timer_live;
                st.telemetry_note = if st.timer_live {
                    "Timer: live".into()
                } else {
                    "Timer: stopped".into()
                };
            })
            .build(cx),
        )
        .child(
            Button::new("at-step-rate", "+12.5 tok/s")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::XSmall)
                .on_press(|s: &mut App, _| {
                    let st = hv(s);
                    st.rate_tps += 12.5;
                    st.timer_secs += 15.0;
                    st.telemetry_note = format!("Rate: {:.1} tok/s", st.rate_tps);
                })
                .build(cx),
        );

    let upgraded_bar = StatusBar::new()
        .key("at-statusbar")
        .leading(
            StatusBarItem::new("Runtime")
                .key("at-sb-runtime")
                .icon(Builtin::Zap)
                .tone(Tone::Success)
                .badge("v2")
                .tooltip("Active worker pool"),
        )
        .leading(
            StatusBarItem::new("Warnings")
                .key("at-sb-warn")
                .icon(Builtin::Warning)
                .tone(Tone::Warning)
                .badge("3")
                .tooltip("Non-fatal diagnostics")
                .on_press(|s: &mut App, _| hv(s).telemetry_note = "Opened 3 warnings".into()),
        )
        .trailing(
            StatusBarItem::new(format!("{:.1} tok/s", h.rate_tps))
                .mono(true)
                .tone(Tone::Accent)
                .tooltip("Streaming token throughput"),
        )
        .build(cx);

    DocPage::of("agent-telemetry")
        .example(
            Example::new(
                "agent-telemetry-effort",
                "Effort indicator & selector",
                stack(
                    cx,
                    [
                        effort_selector,
                        readout(cx, "at-note", h.telemetry_note.as_str()),
                    ],
                ),
            )
            .description("Nine-level reasoning budget indicator with keyboard stepping and inline level chips.")
            .code(
                r#"EffortIndicator::new("effort", s.effort, labels)
    .selector(true)
    .on_change(|s: &mut App, _, lvl| s.effort = lvl)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "agent-telemetry-timers",
                "Elapsed timer, countdown & rate counter",
                stack(cx, [timers_and_rate, upgraded_bar]),
            )
            .description("Live and stopped durations, negative countdowns, rolling throughput figures, and toned StatusBarItems with badges and tooltips."),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------
// 2. AttachmentCard page
// ---------------------------------------------------------------------------

pub fn attachment_card(s: &App, cx: &Cx) -> El<App> {
    let h = &s.modules_blocks.modules_b.harness;
    let labels = attachment_labels();

    let from_composer = Attachment::new("doc-1", "architecture.rs");
    let mut cards = vec![
        AttachmentCard::from_attachment("att-code", &from_composer, labels.clone())
            .bytes(18_432)
            .meta("Rust")
            .on_preview(|s: &mut App, _| hv(s).attachment_note = "Previewed architecture.rs".into())
            .on_remove(|s: &mut App, _| {
                let st = hv(s);
                st.attachment_removed = true;
                st.attachment_note = "Removed architecture.rs".into();
            })
            .build(cx),
        AttachmentCard::new("att-img", "swatch.png", labels.clone())
            .thumbnail(h.sample_pic.clone())
            .bytes(142_800)
            .meta("512×512")
            .state(AttachmentState::Uploading(0.64))
            .on_preview(|s: &mut App, _| hv(s).attachment_note = "Previewed swatch.png".into())
            .build(cx),
    ];

    if !h.attachment_retrying {
        cards.push(
            AttachmentCard::new("att-err", "bundle.tar.gz", labels)
                .bytes(8_420_000)
                .state(AttachmentState::Error("Upload timed out".into()))
                .on_retry(|s: &mut App, _| {
                    let st = hv(s);
                    st.attachment_retrying = true;
                    st.attachment_note = "Retrying bundle.tar.gz".into();
                })
                .on_remove(|s: &mut App, _| {
                    hv(s).attachment_note = "Dismissed bundle.tar.gz".into()
                })
                .build(cx),
        );
    } else {
        cards.push(
            AttachmentCard::new("att-err", "bundle.tar.gz", labels)
                .bytes(8_420_000)
                .state(AttachmentState::Uploading(0.25))
                .build(cx),
        );
    }
    cards.push(readout(cx, "att-note", h.attachment_note.as_str()));

    DocPage::of("attachment-card")
        .example(
            Example::new("attachment-card-states", "Ready, uploading & error states", stack(cx, cards))
                .description("File-kind icons, picture thumbnails, caller-formatted sizes, determinate upload progress, and retry/preview/remove actions.")
                .code(
                    r#"AttachmentCard::from_attachment("att-code", &attachment, labels)
    .bytes(18_432)
    .meta("Rust")
    .on_preview(|s, _| { ... })
    .on_remove(|s, _| { ... })
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------
// 3. CatalogPicker page
// ---------------------------------------------------------------------------

fn catalog_entries() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry::new("model-fast", "Pulse Compact", "models")
            .subtitle("Low-latency routing and structured extraction")
            .scope("workspace")
            .tab("models")
            .tags(["fast", "tools"])
            .facts([("Context", "128k"), ("Latency", "180ms")])
            .icon(Builtin::Zap)
            .tone(Tone::Accent),
        CatalogEntry::new("model-deep", "Atlas Reasoner", "models")
            .subtitle("Multi-step planning and verification")
            .scope("global")
            .tab("models")
            .tags(["reasoning", "tools"])
            .facts([("Context", "200k"), ("Latency", "640ms")])
            .icon(Builtin::Brain)
            .tone(Tone::Success),
        CatalogEntry::new("tool-search", "Codebase Search", "tools")
            .subtitle("Indexed symbol and text lookup")
            .scope("workspace")
            .tab("tools")
            .tags(["fast", "local"])
            .facts([("Scope", "Repo"), ("Mode", "RO")])
            .icon(Builtin::Search)
            .tone(Tone::Neutral),
        CatalogEntry::new("tool-shell", "Sandboxed Runner", "tools")
            .subtitle("Isolated build and test execution")
            .scope("workspace")
            .tab("tools")
            .tags(["local", "tools"])
            .facts([("Net", "Off"), ("Timeout", "60s")])
            .icon(Builtin::SquareTerminal)
            .tone(Tone::Warning),
    ]
}

pub fn catalog_picker(s: &App, cx: &Cx) -> El<App> {
    let h = &s.modules_blocks.modules_b.harness;
    let labels = CatalogPickerLabels {
        name: "Resource catalog".into(),
        search_label: "Filter catalog".into(),
        search_placeholder: "Filter models and tools…".into(),
        all_scopes: "All scopes".into(),
        empty: "No catalog entries match the active filters.".into(),
        confirm_prompt: "Switch active resource to".into(),
        confirm_action: "Confirm".into(),
        cancel_action: "Cancel".into(),
        primary_action: "Select".into(),
        clear_filters: "Clear filters".into(),
        count: Rc::new(|n| format!("{n} entries")),
    };

    let picker = CatalogPicker::new("cp-demo", labels, &h.picker_model, |s: &mut App| {
        &mut hv(s).picker_model
    })
    .scopes([
        CatalogScope::new("workspace", "Workspace").icon(Builtin::Folder),
        CatalogScope::new("global", "Global").icon(Builtin::Globe),
    ])
    .tabs([("models", "Models"), ("tools", "Tools")])
    .filter_tags(["fast", "tools", "reasoning", "local"])
    .groups([
        CatalogGroup::new("models", "Models"),
        CatalogGroup::new("tools", "Tools"),
    ])
    .entries(catalog_entries())
    .height(230.0)
    .require_confirm(true)
    .on_select(|s: &mut App, _, id| hv(s).picker_note = format!("Pending: {id}"))
    .on_confirm(|s: &mut App, _, id| hv(s).picker_note = format!("Confirmed: {id}"))
    .build(cx);

    DocPage::of("catalog-picker")
        .example(
            Example::new(
                "catalog-picker-main",
                "Virtualized catalog picker",
                stack(cx, [picker, readout(cx, "cp-note", h.picker_note.as_str())]),
            )
            .description("Scoped, tabbed, tag-filterable picker backed by weft::list with sticky group headers, fact columns and inline confirmation.")
            .code(
                r#"CatalogPicker::new("picker", labels, &s.model, |s: &mut App| &mut s.model)
    .scopes([CatalogScope::new("workspace", "Workspace")])
    .entries(entries)
    .require_confirm(true)
    .on_confirm(|s, _, id| s.active = id)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------
// 4. PrefsTree page
// ---------------------------------------------------------------------------

pub fn prefs_tree(s: &App, cx: &Cx) -> El<App> {
    let h = &s.modules_blocks.modules_b.harness;
    let labels = PrefsTreeLabels {
        name: "Preferences tree".into(),
        search_label: "Filter preferences".into(),
        search_placeholder: "Filter settings…".into(),
        empty: "No matching preferences.".into(),
        reset: "Reset to default".into(),
        decrease: "Decrease value".into(),
        increase: "Increase value".into(),
        modified_badge: "Modified".into(),
    };

    let tree = PrefsTree::new("pt-demo", labels, h.prefs_sections.clone())
        .collapsed(h.prefs_collapsed.iter().cloned())
        .active(h.prefs_active.clone())
        .query(h.prefs_query.clone())
        .on_query(|s: &mut App, _, q| hv(s).prefs_query = q)
        .on_toggle_section(|s: &mut App, _, sid| {
            let set = &mut hv(s).prefs_collapsed;
            if !set.remove(&sid) {
                set.insert(sid);
            }
        })
        .on_focus_node(|s: &mut App, _, nid| {
            let st = hv(s);
            st.prefs_active = Some(nid.clone());
            st.prefs_note = format!("Focused: {nid}");
        })
        .on_change(|s: &mut App, _, nid, val| {
            let st = hv(s);
            for sec in &mut st.prefs_sections {
                if let Some(node) = sec.nodes.iter_mut().find(|n| n.id == nid) {
                    node.value = val.clone();
                    node.modified = true;
                    break;
                }
            }
            st.prefs_note = format!("Updated: {nid}");
        })
        .on_reset(|s: &mut App, _, nid| {
            let st = hv(s);
            let defaults = default_prefs_sections();
            for (sec, def_sec) in st.prefs_sections.iter_mut().zip(defaults.iter()) {
                for (node, def_node) in sec.nodes.iter_mut().zip(def_sec.nodes.iter()) {
                    if node.id == nid {
                        node.value = def_node.value.clone();
                        node.modified = false;
                    }
                }
            }
            st.prefs_note = format!("Reset: {nid}");
        })
        .build(cx);

    DocPage::of("prefs-tree")
        .example(
            Example::new(
                "prefs-tree-main",
                "Sectioned preferences tree",
                stack(cx, [tree, readout(cx, "pt-note", h.prefs_note.as_str())]),
            )
            .description("Collapsible preference sections with toggle, single-choice, multi-choice, text and bounded numeric rows.")
            .code(
                r#"PrefsTree::new("prefs", labels, s.sections.clone())
    .on_change(|s, _, id, val| s.update_pref(id, val))
    .on_reset(|s, _, id| s.reset_pref(id))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------
// 5. AnnotatedImage page
// ---------------------------------------------------------------------------

pub fn annotated_image(s: &App, cx: &Cx) -> El<App> {
    let h = &s.modules_blocks.modules_b.harness;
    let labels = AnnotatedImageLabels {
        name: "Frame audit capture".into(),
        toggle_overlay: if h.show_annotations {
            "Hide overlay".into()
        } else {
            "Show overlay".into()
        },
        undo: "Undo".into(),
        clear: "Clear".into(),
        count: Rc::new(|n| format!("{n} marks")),
    };

    let viewer = AnnotatedImage::new("ai-demo", h.sample_pic.clone(), labels)
        .annotations(h.annotations.clone())
        .size(460.0, 250.0)
        .show_annotations(h.show_annotations)
        .selected(h.selected_ann)
        .on_select(|s: &mut App, _, idx| {
            let st = hv(s);
            st.selected_ann = Some(idx);
            st.ann_note = format!("Selected mark #{idx}");
        })
        .on_toggle_overlay(|s: &mut App, _| {
            let st = hv(s);
            st.show_annotations = !st.show_annotations;
            st.ann_note = if st.show_annotations {
                "Overlay visible".into()
            } else {
                "Overlay hidden".into()
            };
        })
        .on_undo(|s: &mut App, _| {
            let st = hv(s);
            st.annotations.pop();
            st.ann_note = format!("{} annotations", st.annotations.len());
        })
        .on_clear(|s: &mut App, _| {
            let st = hv(s);
            st.annotations.clear();
            st.selected_ann = None;
            st.ann_note = "Cleared".into();
        })
        .build(cx);

    let reset_btn = row().child(
        Button::new("ai-restore", "Restore sample marks")
            .variant(ButtonVariant::Secondary)
            .size(ButtonSize::XSmall)
            .on_press(|s: &mut App, _| {
                let st = hv(s);
                st.annotations = default_annotations();
                st.show_annotations = true;
                st.ann_note = "Restored 8 annotations".into();
            })
            .build(cx),
    );

    DocPage::of("annotated-image")
        .example(
            Example::new(
                "annotated-image-main",
                "Bounded vector overlay",
                stack(
                    cx,
                    [viewer, reset_btn, readout(cx, "ai-note", h.ann_note.as_str())],
                ),
            )
            .description("Normalized 0..=1 vector overlay supporting pen, marker, box, ellipse, arrow, redaction, step pins and text callouts.")
            .code(
                r#"AnnotatedImage::new("img", picture, labels)
    .annotations(annotations)
    .size(460.0, 250.0)
    .on_toggle_overlay(|s, _| s.show = !s.show)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

// ---------------------------------------------------------------------------
// 6. DocCommentsView page
// ---------------------------------------------------------------------------

pub fn doc_comments(s: &App, cx: &Cx) -> El<App> {
    let h = &s.modules_blocks.modules_b.harness;
    let labels = DocCommentsLabels {
        name: "Design spec review".into(),
        outline_title: "Outline".into(),
        comments_title: "Threads".into(),
        edit: "Edit".into(),
        preview: "Preview".into(),
        editor_label: "Markdown source".into(),
        empty_comments: "No comments yet.".into(),
        thread: CommentThreadLabels {
            name: "Comment thread".into(),
            count: Rc::new(|n| {
                if n == 1 {
                    "1 comment".into()
                } else {
                    format!("{n} comments")
                }
            }),
            resolve: "Resolve".into(),
            resolved: "Resolved".into(),
            reply: "Reply".into(),
            placeholder: "Add a reply…".into(),
            send: "Send".into(),
        },
    };

    let view = DocCommentsView::new("dc-demo", labels, h.doc_markdown.clone())
        .title("frame-scheduler.md")
        .editing(h.doc_editing)
        .active_heading(h.doc_heading.clone())
        .threads(h.doc_threads.clone())
        .on_toggle_edit(|s: &mut App, _| {
            let st = hv(s);
            st.doc_editing = !st.doc_editing;
            st.doc_note = if st.doc_editing {
                "Edit mode".into()
            } else {
                "Preview mode".into()
            };
        })
        .on_edit_markdown(|s: &mut App, _, md| hv(s).doc_markdown = md)
        .on_jump_heading(|s: &mut App, _, hid| {
            let st = hv(s);
            st.doc_heading = hid.clone();
            st.doc_note = format!("Jumped to {hid}");
        })
        .on_toggle_resolved(|s: &mut App, _, tid| {
            let st = hv(s);
            if let Some(th) = st.doc_threads.iter_mut().find(|t| t.id == tid) {
                th.resolved = !th.resolved;
                st.doc_note = format!(
                    "Thread {tid}: {}",
                    if th.resolved { "resolved" } else { "open" }
                );
            }
        })
        .on_toggle_reaction(|s: &mut App, _, tid, rx| {
            let st = hv(s);
            if let Some(th) = st.doc_threads.iter_mut().find(|t| t.id == tid)
                && let Some(item) = th.reactions.iter_mut().find(|r| r.id == rx)
            {
                item.reacted = !item.reacted;
                if item.reacted {
                    item.count += 1;
                } else {
                    item.count = item.count.saturating_sub(1);
                }
            }
        })
        .on_draft(|s: &mut App, _, tid, draft| {
            if let Some(th) = hv(s).doc_threads.iter_mut().find(|t| t.id == tid) {
                th.draft = draft;
            }
        })
        .on_submit(|s: &mut App, _, tid| {
            let st = hv(s);
            if let Some(th) = st.doc_threads.iter_mut().find(|t| t.id == tid) {
                let body = th.draft.trim().to_string();
                if !body.is_empty() {
                    th.entries
                        .push(CommentEntry::new("You", "now", body, Tone::Accent));
                    th.draft.clear();
                    st.doc_note = format!("Replied to {tid}");
                }
            }
        })
        .build(cx);

    DocPage::of("doc-comments")
        .example(
            Example::new(
                "doc-comments-main",
                "Document review workspace",
                stack(cx, [view, readout(cx, "dc-note", h.doc_note.as_str())]),
            )
            .description("Markdown document paired with an AnchorToc outline, anchored CommentThreads and a live Preview/Edit toggle.")
            .code(
                r#"DocCommentsView::new("doc", labels, s.markdown.clone())
    .editing(s.editing)
    .threads(s.threads.clone())
    .on_toggle_edit(|s, _| s.editing = !s.editing)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
