//! AI agent review, generative UI, and interactive prototype tools:
//! [`PlanAnnotator`], [`GenUiRenderer`], [`CoworkerQueue`], and [`PrototypePinStage`].

use std::collections::BTreeMap;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text, wrap_row,
};
use weft_genui::Value;

use crate::breakpoint::{Breakpoint, Layout};
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::genui::{GenUiActionEvent, GenUiLabels, GenUiSession, GenUiView};
use crate::look::{Action, Handler, Press, Pressing, pressable, quick, tone_color, tone_ink};
use crate::segment_track::{Segment, SegmentTrack};
use crate::tag::Tag;

// ---------------------------------------------------------------------------
// 1. PlanAnnotator (Visual Coding Agent Plan Review)
// ---------------------------------------------------------------------------

/// Review mark attached to one line/step inside a [`PlanAnnotator`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlanMark {
    /// No inline annotation yet.
    #[default]
    None,
    /// Step approved ("looks good").
    Approved,
    /// Step flagged with a revision comment.
    Comment,
    /// Step marked for deletion before execution.
    Delete,
}

impl PlanMark {
    /// Cycles `None -> Approved -> Comment -> Delete -> None`.
    pub fn next(self) -> PlanMark {
        match self {
            PlanMark::None => PlanMark::Approved,
            PlanMark::Approved => PlanMark::Comment,
            PlanMark::Comment => PlanMark::Delete,
            PlanMark::Delete => PlanMark::None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            PlanMark::None => "Mark",
            PlanMark::Approved => "Approved",
            PlanMark::Comment => "Note",
            PlanMark::Delete => "Remove",
        }
    }

    fn tone(self) -> Tone {
        match self {
            PlanMark::None => Tone::Neutral,
            PlanMark::Approved => Tone::Success,
            PlanMark::Comment => Tone::Warning,
            PlanMark::Delete => Tone::Danger,
        }
    }
}

/// One step line inside an agent execution plan reviewed by [`PlanAnnotator`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanLine {
    /// Unique step id.
    pub id: String,
    /// Markdown / plan instruction text.
    pub text: String,
    /// Current inline review mark.
    pub mark: PlanMark,
    /// Optional reviewer note attached when marked as [`PlanMark::Comment`].
    pub note: Option<String>,
}

impl PlanLine {
    /// Creates a plan step line.
    pub fn new(id: impl Into<String>, text: impl Into<String>, mark: PlanMark) -> PlanLine {
        PlanLine {
            id: id.into(),
            text: text.into(),
            mark,
            note: None,
        }
    }

    /// Attaches an inline reviewer comment note.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }
}

/// Visual coding-agent plan review studio with line-numbered plan steps,
/// clickable inline Approve / Note / Remove annotations, revision diff pill, and gated
/// decision controls (`Send Feedback`, `Approve with Notes`, `Approve Plan`).
pub struct PlanAnnotator<S> {
    key: Key,
    title: String,
    revision: String,
    lines: Vec<PlanLine>,
    on_cycle_mark: Option<Handler<S, String>>,
    on_decision: Option<Handler<S, &'static str>>,
}

impl<S: 'static> PlanAnnotator<S> {
    /// Creates a plan review studio.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        revision: impl Into<String>,
        lines: impl IntoIterator<Item = PlanLine>,
    ) -> PlanAnnotator<S> {
        PlanAnnotator {
            key: key.into(),
            title: title.into(),
            revision: revision.into(),
            lines: lines.into_iter().collect(),
            on_cycle_mark: None,
            on_decision: None,
        }
    }

    /// Called with the step id when cycling its inline mark.
    pub fn on_cycle_mark(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_cycle_mark = Some(Rc::new(f));
        self
    }

    /// Called with `"feedback"`, `"approve_notes"`, or `"approve"`.
    pub fn on_decision(mut self, f: impl Fn(&mut S, &mut Act, &'static str) + 'static) -> Self {
        self.on_decision = Some(Rc::new(f));
        self
    }

    /// Builds the plan annotator element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let annotated = self
            .lines
            .iter()
            .filter(|l| l.mark != PlanMark::None)
            .count();

        let header = row()
            .w_full()
            .pad_xy(12.0, 9.0)
            .align(Align::Center)
            .gap(8.0)
            .child(icon(Builtin::ListChecks).size(14.0).color(c.accent).into())
            .child(
                text(self.title)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0),
            )
            .child(Tag::new(self.revision).tone(Tone::Accent).build(cx))
            .child(
                text(format!("{annotated} marked"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );

        let mut body = col().w_full();
        for (i, line) in self.lines.into_iter().enumerate() {
            if i > 0 {
                body = body.child(Divider::horizontal().build(cx));
            }
            let tone = line.mark.tone();
            let stripe = if line.mark == PlanMark::None {
                Color::TRANSPARENT
            } else {
                tone_color(t, tone)
            };
            let row_bg = if line.mark == PlanMark::None {
                Color::TRANSPARENT
            } else {
                tone_color(t, tone).with_alpha(if t.scheme.is_dark() { 0.09 } else { 0.07 })
            };

            let mut mark_btn = Tag::new(line.mark.label())
                .key(format!("{}:m:{}", self.key, line.id))
                .tone(tone);
            if let Some(cb) = &self.on_cycle_mark {
                let f = Rc::clone(cb);
                let id = line.id;
                mark_btn = mark_btn.on_press(move |s, a| f(s, a, id.clone()));
            }
            let mark_btn = mark_btn
                .build(cx)
                .label(format!("Cycle annotation on line {}", i + 1));

            let mut line_col =
                col()
                    .grow(1.0)
                    .gap(4.0)
                    .child(text(line.text).font_size(t.text.sm.size).color(
                        if line.mark == PlanMark::Delete {
                            tone_ink(t, Tone::Danger)
                        } else {
                            c.text_strong
                        },
                    ));
            if line.mark == PlanMark::Comment
                && let Some(note) = line.note
            {
                line_col = line_col.child(
                    card_frame(t, CardStyle::Tone(Tone::Warning), row())
                        .pad_xy(8.0, 4.0)
                        .gap(6.0)
                        .align(Align::Center)
                        .child(icon(Builtin::PenLine).size(11.0).color(c.warning).into())
                        .child(text(note).font_size(t.text.xs.size).color(c.text_body)),
                );
            }

            body = body.child(
                row()
                    .w_full()
                    .fill(row_bg)
                    .child(el().w(3.0).fill(stripe).shrink(0.0))
                    .child(
                        row()
                            .grow(1.0)
                            .pad_xy(10.0, 8.0)
                            .gap(10.0)
                            .align(Align::Center)
                            .child(
                                text(format!("{:02}", i + 1))
                                    .w(20.0)
                                    .shrink(0.0)
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted),
                            )
                            .child(line_col)
                            .child(mark_btn),
                    ),
            );
        }

        let decision_btn = |slug: &'static str, lbl: &str, primary: bool| {
            let mut b = Button::new(format!("{}:dec:{slug}", self.key), lbl)
                .size(ButtonSize::Compact)
                .variant(if primary {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                });
            if let Some(cb) = &self.on_decision {
                let f = Rc::clone(cb);
                b = b.on_press(move |s, a| f(s, a, slug));
            }
            b.build(cx)
        };

        let footer = row()
            .w_full()
            .pad_xy(12.0, 8.0)
            .align(Align::Center)
            .gap(6.0)
            .child(
                text("Review plan before agent edits files")
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .grow(1.0),
            )
            .child(decision_btn("feedback", "Send Feedback", false))
            .child(decision_btn("approve_notes", "Approve w/ Notes", false))
            .child(decision_btn("approve", "Approve Plan", true));

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label("Plan annotator")
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(body)
            .child(Divider::horizontal().build(cx))
            .child(footer)
    }
}

// ---------------------------------------------------------------------------
// 2. GenUiRenderer (Compact Generative UI DSL Parser + Renderer)
// ---------------------------------------------------------------------------

/// One parsed generative UI block from a compact streaming DSL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenBlock {
    /// Headline KPI metric (`metric|label|value|delta`).
    Metric {
        /// Metric title.
        label: String,
        /// Value string.
        value: String,
        /// Delta string.
        delta: String,
    },
    /// Semantic status callout (`callout|tone|text`).
    Callout {
        /// Semantic tone.
        tone: Tone,
        /// Body text.
        text: String,
    },
    /// Key-value fact row (`kv|key|value`).
    Kv {
        /// Key label.
        key: String,
        /// Value text.
        value: String,
    },
    /// Action button pair (`actions|primary|secondary`).
    Actions {
        /// Primary button label.
        primary: String,
        /// Secondary button label.
        secondary: String,
    },
}

/// Parses a compact token-efficient streaming UI DSL (one component per line,
/// pipe-delimited `kind|arg1|arg2|...`) into structured [`GenBlock`]s.
pub fn parse_genui_dsl(source: &str) -> Vec<GenBlock> {
    let mut out = Vec::new();
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        match parts.first().copied().unwrap_or("") {
            "metric" if parts.len() >= 4 => out.push(GenBlock::Metric {
                label: parts[1].into(),
                value: parts[2].into(),
                delta: parts[3].into(),
            }),
            "callout" if parts.len() >= 3 => {
                let tone = match parts[1] {
                    "success" => Tone::Success,
                    "warning" => Tone::Warning,
                    "danger" => Tone::Danger,
                    "accent" => Tone::Accent,
                    _ => Tone::Neutral,
                };
                out.push(GenBlock::Callout {
                    tone,
                    text: parts[2].into(),
                });
            }
            "kv" if parts.len() >= 3 => out.push(GenBlock::Kv {
                key: parts[1].into(),
                value: parts[2].into(),
            }),
            "actions" if parts.len() >= 3 => out.push(GenBlock::Actions {
                primary: parts[1].into(),
                secondary: parts[2].into(),
            }),
            _ => {}
        }
    }
    out
}

type SessionWrite<S> = Rc<dyn Fn(&mut S) -> &mut GenUiSession>;
type ToAssistantCb<S> =
    Rc<dyn Fn(&mut S, &mut Act, String, Option<Value>, BTreeMap<String, Value>)>;
type ToolCallCb<S> = Rc<dyn Fn(&mut S, &mut Act, String, Value)>;

struct StreamingSpec<S> {
    session: GenUiSession,
    labels: GenUiLabels,
    write: Option<SessionWrite<S>>,
    on_to_assistant: Option<ToAssistantCb<S>>,
    on_open_url: Option<Handler<S, String>>,
    on_tool_call: Option<ToolCallCb<S>>,
    on_event: Option<Handler<S, GenUiActionEvent>>,
}

/// Side-by-side Generative UI studio showing a compact streaming UI DSL
/// token stream on the left and its live native Rust GPU-rendered component tree on the right.
pub struct GenUiRenderer<S> {
    key: Key,
    dsl: String,
    preset_idx: usize,
    on_preset: Option<Handler<S, usize>>,
    on_action: Option<Handler<S, String>>,
    streaming: Option<StreamingSpec<S>>,
}

impl<S: 'static> GenUiRenderer<S> {
    /// Creates a streaming generative UI renderer.
    pub fn new(key: impl Into<Key>, dsl: impl Into<String>, preset_idx: usize) -> GenUiRenderer<S> {
        GenUiRenderer {
            key: key.into(),
            dsl: dsl.into(),
            preset_idx: preset_idx.min(2),
            on_preset: None,
            on_action: None,
            streaming: None,
        }
    }

    /// Switches this studio renderer into live [`GenUiSession`] mode, rendering the streaming
    /// `weft-genui` DSL pane, token-savings comparison, interactive [`GenUiView`] preview, and
    /// bounded action log using caller-supplied `labels`.
    pub fn streaming(mut self, session: &GenUiSession, labels: &GenUiLabels) -> Self {
        self.streaming = Some(StreamingSpec {
            session: session.clone(),
            labels: labels.clone(),
            write: None,
            on_to_assistant: None,
            on_open_url: None,
            on_tool_call: None,
            on_event: None,
        });
        self
    }

    /// Binds interactive preview controls in [`Self::streaming`] mode to a mutable
    /// [`GenUiSession`] stored in `S`.
    pub fn bind_session(mut self, write: impl Fn(&mut S) -> &mut GenUiSession + 'static) -> Self {
        if let Some(spec) = &mut self.streaming {
            spec.write = Some(Rc::new(write));
        }
        self
    }

    /// Called when the streaming preview dispatches `@ToAssistant`.
    pub fn on_to_assistant(
        mut self,
        f: impl Fn(&mut S, &mut Act, String, Option<Value>, BTreeMap<String, Value>) + 'static,
    ) -> Self {
        if let Some(spec) = &mut self.streaming {
            spec.on_to_assistant = Some(Rc::new(f));
        }
        self
    }

    /// Called when the streaming preview dispatches a safe `@OpenUrl`.
    pub fn on_open_url(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        if let Some(spec) = &mut self.streaming {
            spec.on_open_url = Some(Rc::new(f));
        }
        self
    }

    /// Called when the streaming preview dispatches `@CallTool` or a `Mutation`.
    pub fn on_tool_call(mut self, f: impl Fn(&mut S, &mut Act, String, Value) + 'static) -> Self {
        if let Some(spec) = &mut self.streaming {
            spec.on_tool_call = Some(Rc::new(f));
        }
        self
    }

    /// Called for every [`GenUiActionEvent`] dispatched inside [`Self::streaming`] mode.
    pub fn on_genui_event(
        mut self,
        f: impl Fn(&mut S, &mut Act, GenUiActionEvent) + 'static,
    ) -> Self {
        if let Some(spec) = &mut self.streaming {
            spec.on_event = Some(Rc::new(f));
        }
        self
    }

    /// Called when switching sample streaming payloads (`0`, `1`, `2`).
    pub fn on_preset(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_preset = Some(Rc::new(f));
        self
    }

    /// Called when pressing a generated action button inside the rendered UI.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the generative UI studio element.
    pub fn build(self, cx: &Cx) -> El<S> {
        if let Some(spec) = self.streaming {
            return build_streaming_studio(self.key, spec, cx);
        }
        let t = cx.theme();
        let c = &t.colors;
        let blocks = parse_genui_dsl(&self.dsl);
        let approx_tokens = self.dsl.split_whitespace().count();

        let mut presets = SegmentTrack::new(format!("{}:presets", self.key), "Sample stream")
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(Some(self.preset_idx));
        for lbl in ["Deploy Card", "Incident Brief", "Benchmark"] {
            presets = presets.segment(Segment::new(lbl));
        }
        let presets = presets.build_with(cx, |i, cell| {
            let mut cell = cell
                .key(format!("{}:p:{i}", self.key))
                .role(Role::Tab)
                .label(["Deploy Card", "Incident Brief", "Benchmark"][i])
                .selected(i == self.preset_idx)
                .focusable();
            if let Some(cb) = &self.on_preset {
                let f = Rc::clone(cb);
                cell = cell.on_press_with(move |s, a| f(s, a, i));
            }
            cell
        });

        let mut dsl_pane = card_frame(t, CardStyle::Sunken, col())
            .w(0.0)
            .grow(1.0)
            .pad(10.0)
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text("GenUI stream")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_muted)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("~{approx_tokens} tok"))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.accent),
                    ),
            );
        for line in self.dsl.lines() {
            dsl_pane = dsl_pane.child(
                text(line.to_string())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_body),
            );
        }

        let mut rendered = card_frame(t, CardStyle::Panel, col())
            .w(0.0)
            .grow(1.15)
            .pad(12.0)
            .gap(8.0)
            .child(
                text("Rendered native UI")
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            );

        for (i, blk) in blocks.into_iter().enumerate() {
            match blk {
                GenBlock::Metric {
                    label,
                    value,
                    delta,
                } => {
                    rendered = rendered.child(
                        card_frame(t, CardStyle::Sunken, row())
                            .w_full()
                            .pad(10.0)
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(1.0)
                                    .child(
                                        text(label).font_size(t.text.xs.size).color(c.text_muted),
                                    )
                                    .child(
                                        text(value)
                                            .family(Family::Mono)
                                            .font_size(t.text.lg.size)
                                            .weight(t.text.weight.bold)
                                            .color(c.text_strong),
                                    ),
                            )
                            .child(Tag::new(delta).tone(Tone::Success).build(cx)),
                    );
                }
                GenBlock::Callout { tone, text: msg } => {
                    rendered = rendered.child(
                        card_frame(t, CardStyle::Tone(tone), row())
                            .w_full()
                            .pad_xy(10.0, 7.0)
                            .gap(8.0)
                            .align(Align::Center)
                            .child(
                                icon(Builtin::CircleCheck)
                                    .size(13.0)
                                    .color(tone_ink(t, tone))
                                    .into(),
                            )
                            .child(text(msg).font_size(t.text.xs.size).color(tone_ink(t, tone))),
                    );
                }
                GenBlock::Kv { key: k, value: v } => {
                    rendered = rendered.child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                text(k)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted)
                                    .grow(1.0),
                            )
                            .child(
                                text(v)
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_strong),
                            ),
                    );
                }
                GenBlock::Actions { primary, secondary } => {
                    let mut p_btn = Button::new(format!("{}:act:{i}:p", self.key), primary.clone())
                        .size(ButtonSize::Compact);
                    let mut s_btn =
                        Button::new(format!("{}:act:{i}:s", self.key), secondary.clone())
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Compact);
                    if let Some(cb) = &self.on_action {
                        let f1 = Rc::clone(cb);
                        p_btn = p_btn.on_press(move |s, a| f1(s, a, primary.clone()));
                        let f2 = Rc::clone(cb);
                        s_btn = s_btn.on_press(move |s, a| f2(s, a, secondary.clone()));
                    }
                    rendered = rendered.child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .child(p_btn.build(cx))
                            .child(s_btn.build(cx)),
                    );
                }
            }
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Generative UI Renderer")
            .w_full()
            .gap(10.0)
            .child(presets)
            .child(
                row()
                    .w_full()
                    .align(Align::Start)
                    .gap(10.0)
                    .child(dsl_pane)
                    .child(rendered),
            )
    }
}

fn build_streaming_studio<S: 'static>(key: Key, spec: StreamingSpec<S>, cx: &Cx) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let labels = &spec.labels;
    let dsl_tok = spec.session.estimated_dsl_tokens();
    let json_tok = spec.session.estimated_json_tokens();
    let saved_pct = spec.session.token_savings_pct();
    let savings_str = (labels.format_token_savings)(dsl_tok, json_tok, saved_pct);

    let narrow = Layout::of(cx).at_most(Breakpoint::S);
    let mut dsl_lines = col().w_full().gap(t.spacing.s1 * 0.5);
    for line in spec.session.source().lines() {
        dsl_lines = dsl_lines.child(
            text(line.to_string())
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_body)
                .wrap(true),
        );
    }

    let mut dsl_pane = card_frame(t, CardStyle::Sunken, col())
        .key(format!("{key}:stream"))
        .pad(t.spacing.s3)
        .gap(t.spacing.s2)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    text(labels.stream_heading.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted)
                        .grow(1.0),
                )
                .child(
                    Tag::new(savings_str)
                        .key(format!("{key}:savings"))
                        .tone(Tone::Success)
                        .build(cx),
                ),
        )
        .child(
            col()
                .w_full()
                .max_h(if narrow { 220.0 } else { 420.0 })
                .scroll_y()
                .child(dsl_lines),
        );
    dsl_pane = if narrow {
        dsl_pane.w_full()
    } else {
        dsl_pane.w(0.0).grow(0.88)
    };

    let mut view = GenUiView::new(format!("{key}:view"), &spec.session, labels.clone());
    if let Some(w) = spec.write {
        view = view.bind(move |s| w(s));
    }
    if let Some(cb) = spec.on_to_assistant {
        view = view.on_to_assistant(move |s, a, m, c_val, fv| cb(s, a, m, c_val, fv));
    }
    if let Some(cb) = spec.on_open_url {
        view = view.on_open_url(move |s, a, u| cb(s, a, u));
    }
    if let Some(cb) = spec.on_tool_call {
        view = view.on_tool_call(move |s, a, tool, args| cb(s, a, tool, args));
    }
    if let Some(cb) = spec.on_event {
        view = view.on_event(move |s, a, ev| cb(s, a, ev));
    }

    let mut preview_pane = card_frame(t, CardStyle::Panel, col())
        .key(format!("{key}:preview"))
        .pad(t.spacing.s3)
        .gap(t.spacing.s2)
        .child(
            text(labels.preview_heading.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted),
        )
        .child(view.build(cx));
    preview_pane = if narrow {
        preview_pane.w_full()
    } else {
        preview_pane.w(0.0).grow(1.32)
    };

    let mut log_pane = card_frame(t, CardStyle::Sunken, col())
        .key(format!("{key}:log"))
        .w_full()
        .pad(t.spacing.s3)
        .gap(t.spacing.s1)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    text(labels.action_log_heading.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted)
                        .grow(1.0),
                )
                .child(
                    text(format!("{}", spec.session.action_log().len()))
                        .key(format!("{key}:log:count"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
        );
    let log_entries = spec.session.action_log();
    if log_entries.is_empty() {
        log_pane = log_pane.child(
            text(labels.no_actions.clone())
                .font_size(t.text.xs.size)
                .color(c.text_muted),
        );
    } else {
        for (idx, ev) in log_entries.iter().rev().take(8).enumerate() {
            log_pane = log_pane.child(
                text((labels.format_action_event)(ev))
                    .key(format!("{key}:log:{idx}"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_body)
                    .wrap(true),
            );
        }
    }

    let split = if narrow {
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(dsl_pane)
            .child(preview_pane)
    } else {
        row()
            .w_full()
            .align(Align::Start)
            .gap(t.spacing.s3)
            .child(dsl_pane)
            .child(preview_pane)
    };

    col()
        .key(key)
        .role(Role::Region)
        .label(labels.region.clone())
        .w_full()
        .gap(t.spacing.s3)
        .child(split)
        .child(log_pane)
}

// ---------------------------------------------------------------------------
// 3. CoworkerQueue (Local Desktop AI Agent Task & Sandbox Queue)
// ---------------------------------------------------------------------------

/// One local autonomous task inside a [`CoworkerQueue`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoworkerTask {
    /// Unique task id.
    pub id: String,
    /// Human-readable task summary.
    pub title: String,
    /// Sandbox permission chips (e.g. `["Read ~/docs", "Net: off"]`).
    pub scopes: Vec<String>,
    /// Whether the user has granted execution permission.
    pub approved: bool,
}

impl CoworkerTask {
    /// Creates a desktop coworker task.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        scopes: impl IntoIterator<Item = impl Into<String>>,
        approved: bool,
    ) -> CoworkerTask {
        CoworkerTask {
            id: id.into(),
            title: title.into(),
            scopes: scopes.into_iter().map(Into::into).collect(),
            approved,
        }
    }
}

/// Local desktop AI coworker task queue showing
/// per-task sandbox scope badges and one-click Grant / Pause toggles.
pub struct CoworkerQueue<S> {
    key: Key,
    tasks: Vec<CoworkerTask>,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> CoworkerQueue<S> {
    /// Creates a desktop coworker task queue.
    pub fn new(
        key: impl Into<Key>,
        tasks: impl IntoIterator<Item = CoworkerTask>,
    ) -> CoworkerQueue<S> {
        CoworkerQueue {
            key: key.into(),
            tasks: tasks.into_iter().collect(),
            on_toggle: None,
        }
    }

    /// Called with the toggled task id.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the coworker queue element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut list = col().w_full();
        for (i, task) in self.tasks.into_iter().enumerate() {
            if i > 0 {
                list = list.child(Divider::horizontal().build(cx));
            }
            let mut chips = wrap_row().gap(4.0);
            for sc in task.scopes {
                chips = chips.child(Tag::new(sc).build(cx));
            }
            let mut btn = Button::new(
                format!("{}:t:{}", self.key, task.id),
                if task.approved { "Running" } else { "Allow" },
            )
            .size(ButtonSize::XSmall);
            if task.approved {
                btn = btn.variant(ButtonVariant::Secondary).tone(Tone::Success);
            }
            if let Some(cb) = &self.on_toggle {
                let f = Rc::clone(cb);
                let id = task.id;
                btn = btn.on_press(move |s, a| f(s, a, id.clone()));
            }
            let btn = btn.build(cx).label(if task.approved {
                "Pause task"
            } else {
                "Approve scope"
            });

            list = list.child(
                row()
                    .w_full()
                    .pad_xy(12.0, 9.0)
                    .gap(10.0)
                    .align(Align::Center)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(4.0)
                            .child(
                                text(task.title)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                            .child(chips),
                    )
                    .child(btn),
            );
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label("Local coworker queue")
            .w_full()
            .clip()
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 4. PrototypePinStage (Interactive Prototype Review & Feedback Pins)
// ---------------------------------------------------------------------------

/// One clickable review pin placed on a [`PrototypePinStage`].
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewPin {
    /// Pin number (`1`, `2`, `3`).
    pub number: u8,
    /// Horizontal fractional position (`0.1..=0.9`).
    pub x: f32,
    /// Vertical fractional position (`0.15..=0.85`).
    pub y: f32,
    /// Author name.
    pub author: String,
    /// Feedback note.
    pub comment: String,
}

impl ReviewPin {
    /// Creates a canvas feedback pin.
    pub fn new(
        number: u8,
        x: f32,
        y: f32,
        author: impl Into<String>,
        comment: impl Into<String>,
    ) -> ReviewPin {
        ReviewPin {
            number,
            x: x.clamp(0.08, 0.92),
            y: y.clamp(0.12, 0.88),
            author: author.into(),
            comment: comment.into(),
        }
    }
}

/// Interactive prototype review stage with Desktop/Mobile
/// viewport toggle, numbered clickable canvas feedback pins, and a live comment inspector.
pub struct PrototypePinStage<S> {
    key: Key,
    mobile: bool,
    pins: Vec<ReviewPin>,
    selected_pin: u8,
    on_toggle_viewport: Option<Action<S>>,
    on_select_pin: Option<Handler<S, u8>>,
}

impl<S: 'static> PrototypePinStage<S> {
    /// Creates a prototype pin review stage.
    pub fn new(
        key: impl Into<Key>,
        mobile: bool,
        pins: impl IntoIterator<Item = ReviewPin>,
        selected_pin: u8,
    ) -> PrototypePinStage<S> {
        PrototypePinStage {
            key: key.into(),
            mobile,
            pins: pins.into_iter().collect(),
            selected_pin,
            on_toggle_viewport: None,
            on_select_pin: None,
        }
    }

    /// Called when toggling between Desktop and Mobile viewport preview.
    pub fn on_toggle_viewport(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_viewport = Some(Rc::new(f));
        self
    }

    /// Called when clicking a numbered review pin.
    pub fn on_select_pin(mut self, f: impl Fn(&mut S, &mut Act, u8) + 'static) -> Self {
        self.on_select_pin = Some(Rc::new(f));
        self
    }

    /// Builds the prototype pin stage element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let stage_w = if self.mobile { 220.0 } else { 380.0 };
        let stage_h = 148.0;

        let mut vp_btn = Button::new(
            format!("{}:vp", self.key),
            if self.mobile {
                "Mobile 390px"
            } else {
                "Desktop 1280px"
            },
        )
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::XSmall);
        if let Some(cb) = self.on_toggle_viewport {
            vp_btn = vp_btn.on_press(move |s, a| cb(s, a));
        }
        let vp_btn = vp_btn.build(cx).label("Toggle viewport");

        let mut frame = card_frame(t, CardStyle::Sunken, el())
            .size(stage_w, stage_h)
            .clip()
            .animate(quick(t))
            .child(
                col()
                    .w_full()
                    .h_full()
                    .pad(12.0)
                    .gap(8.0)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(6.0)
                            .child(el().w(44.0).h(8.0).radius(4.0).fill(c.line_strong))
                            .child(el().grow(1.0))
                            .child(el().w(28.0).h(8.0).radius(4.0).fill(c.line))
                            .child(
                                el().w(28.0)
                                    .h(8.0)
                                    .radius(4.0)
                                    .fill(c.accent.with_alpha(0.5)),
                            ),
                    )
                    .child(
                        el().w_full()
                            .h(44.0)
                            .radius(6.0)
                            .fill(c.raised)
                            .border(1.0, c.line),
                    )
                    .child(
                        row()
                            .w_full()
                            .grow(1.0)
                            .gap(6.0)
                            .child(
                                el().grow(1.0)
                                    .h_full()
                                    .radius(6.0)
                                    .fill(c.raised)
                                    .border(1.0, c.line),
                            )
                            .child(
                                el().grow(1.0)
                                    .h_full()
                                    .radius(6.0)
                                    .fill(c.raised)
                                    .border(1.0, c.line),
                            ),
                    ),
            );

        for pin in &self.pins {
            let active = pin.number == self.selected_pin;
            let mut dot = row()
                .key(format!("{}:pin:{}", self.key, pin.number))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(format!("Pin {}", pin.number))
                .selected(active)
                .absolute()
                .left(pin.x * stage_w - 11.0)
                .top(pin.y * stage_h - 11.0)
                .size(22.0, 22.0)
                .center()
                .radius(11.0)
                .fill(if active { c.accent } else { c.raised })
                .border(1.5, c.accent)
                .animate(quick(t))
                .child(
                    text(format!("{}", pin.number))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.bold)
                        .color(if active { c.on_accent } else { c.accent }),
                );
            if let Some(cb) = &self.on_select_pin {
                let f = Rc::clone(cb);
                let num = pin.number;
                dot = dot.on_press_with(move |s, a| f(s, a, num));
            }
            frame = frame.child(pressable(t, dot, false).focus_ring(Color::TRANSPARENT));
        }

        let active_pin = self
            .pins
            .iter()
            .find(|p| p.number == self.selected_pin)
            .or_else(|| self.pins.first());

        let note_bar = if let Some(p) = active_pin {
            card_frame(t, CardStyle::Sunken, row())
                .w_full()
                .pad_xy(10.0, 7.0)
                .gap(8.0)
                .align(Align::Center)
                .child(
                    text(format!("#{} {}", p.number, p.author))
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(p.comment.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .grow(1.0),
                )
        } else {
            row()
        };

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Prototype review stage")
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text("Interactive Prototype Canvas")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(vp_btn),
            )
            .child(row().w_full().center().child(frame))
            .child(note_bar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_genui_dsl_extracts_metrics_callouts_kv_and_actions() {
        let src = r#"
            # comment line
            metric|Frame p99|2.39 ms|-11%
            callout|success|All checks green
            kv|Backend|Metal 120 Hz
            actions|Deploy|Export
        "#;
        let blocks = parse_genui_dsl(src);
        assert_eq!(blocks.len(), 4);
        assert!(matches!(blocks[0], GenBlock::Metric { .. }));
        assert!(matches!(
            blocks[1],
            GenBlock::Callout {
                tone: Tone::Success,
                ..
            }
        ));
    }

    #[test]
    fn plan_mark_cycles_cleanly_through_all_four_states() {
        assert_eq!(PlanMark::None.next(), PlanMark::Approved);
        assert_eq!(PlanMark::Approved.next(), PlanMark::Comment);
        assert_eq!(PlanMark::Comment.next(), PlanMark::Delete);
        assert_eq!(PlanMark::Delete.next(), PlanMark::None);
    }
}
