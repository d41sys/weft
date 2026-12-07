//! AI agent review, generative UI, and interactive prototype tools:
//! [`PlanAnnotator`], [`GenUiRenderer`], [`CoworkerQueue`], and [`PrototypePinStage`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text, wrap_row,
};

use crate::choice::Tone;
use crate::look::{
    Action, Handler, held, held_surface, hover, hover_selected, hover_surface, pressable, quick,
    scaled, selected_fill, tone_color, tone_ink, tone_tint,
};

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
            .child(
                row()
                    .h(18.0)
                    .pad_xy(6.0, 0.0)
                    .center()
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, Tone::Accent))
                    .child(
                        text(self.revision)
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .weight(t.text.weight.semibold)
                            .color(tone_ink(t, Tone::Accent)),
                    ),
            )
            .child(
                text(format!("{annotated} marked"))
                    .family(Family::Mono)
                    .font_size(scaled(t, 11.0))
                    .color(c.text_muted),
            );

        let mut body = col().w_full();
        for (i, line) in self.lines.into_iter().enumerate() {
            if i > 0 {
                body = body.child(el().w_full().h(1.0).fill(c.line));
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

            let mut mark_btn = row()
                .key(format!("{}:m:{}", self.key, line.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Cycle annotation on line {}", i + 1))
                .w(68.0)
                .shrink(0.0)
                .h(22.0)
                .center()
                .radius(t.radii.pill)
                .fill(if line.mark == PlanMark::None {
                    c.sunken
                } else {
                    tone_tint(t, tone)
                })
                .hover_fill(if line.mark == PlanMark::None {
                    hover_surface(t, c.sunken)
                } else {
                    tone_tint(t, tone)
                })
                .border(
                    1.0,
                    if line.mark == PlanMark::None {
                        c.line
                    } else {
                        tone_color(t, tone).with_alpha(0.45)
                    },
                )
                .animate(quick(t))
                .child(
                    text(line.mark.label())
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.semibold)
                        .color(if line.mark == PlanMark::None {
                            c.text_muted
                        } else {
                            tone_ink(t, tone)
                        }),
                );
            if let Some(ref cb) = self.on_cycle_mark {
                let f = Rc::clone(cb);
                let id = line.id;
                mark_btn = mark_btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }

            let mut line_col =
                col()
                    .grow(1.0)
                    .gap(4.0)
                    .child(text(line.text).font_size(scaled(t, 12.0)).color(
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
                    row()
                        .pad_xy(8.0, 4.0)
                        .gap(6.0)
                        .align(Align::Center)
                        .radius(4.0)
                        .fill(c.raised)
                        .border(1.0, c.warning.with_alpha(0.45))
                        .child(icon(Builtin::PenLine).size(11.0).color(c.warning).into())
                        .child(text(note).font_size(scaled(t, 11.0)).color(c.text_body)),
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
                                    .font_size(scaled(t, 11.0))
                                    .color(c.text_muted),
                            )
                            .child(line_col)
                            .child(pressable(t, mark_btn, false).focus_ring(Color::TRANSPARENT)),
                    ),
            );
        }

        let decision_btn = |slug: &'static str, lbl: &str, primary: bool| {
            let mut b = row()
                .key(format!("{}:dec:{slug}", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(lbl)
                .h(28.0)
                .pad_xy(10.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if primary { c.accent } else { c.sunken })
                .hover_fill(if primary {
                    hover_surface(t, c.accent)
                } else {
                    hover_surface(t, c.sunken)
                })
                .pressed_fill(if primary {
                    held_surface(t, c.accent)
                } else {
                    held_surface(t, c.sunken)
                })
                .border(1.0, if primary { c.accent } else { c.line })
                .animate(quick(t))
                .child(
                    text(lbl)
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.semibold)
                        .color(if primary { c.on_accent } else { c.text_strong }),
                );
            if let Some(ref cb) = self.on_decision {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, slug));
            }
            pressable(t, b, false).focus_ring(Color::TRANSPARENT)
        };

        let footer = row()
            .w_full()
            .pad_xy(12.0, 8.0)
            .align(Align::Center)
            .gap(6.0)
            .child(
                text("Review plan before agent edits files")
                    .font_size(scaled(t, 11.0))
                    .color(c.text_muted)
                    .grow(1.0),
            )
            .child(decision_btn("feedback", "Send Feedback", false))
            .child(decision_btn("approve_notes", "Approve w/ Notes", false))
            .child(decision_btn("approve", "Approve Plan", true));

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Plan annotator")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(body)
            .child(el().w_full().h(1.0).fill(c.line))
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

/// Side-by-side Generative UI studio showing a compact streaming UI DSL
/// token stream on the left and its live native Rust GPU-rendered component tree on the right.
pub struct GenUiRenderer<S> {
    key: Key,
    dsl: String,
    preset_idx: usize,
    on_preset: Option<Handler<S, usize>>,
    on_action: Option<Handler<S, String>>,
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
        }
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
        let t = cx.theme();
        let c = &t.colors;
        let blocks = parse_genui_dsl(&self.dsl);
        let approx_tokens = self.dsl.split_whitespace().count();

        let mut presets = row().align(Align::Center).gap(4.0);
        for (i, lbl) in ["Deploy Card", "Incident Brief", "Benchmark"]
            .iter()
            .enumerate()
        {
            let active = i == self.preset_idx;
            let mut b = row()
                .key(format!("{}:p:{i}", self.key))
                .role(Role::Tab)
                .label(*lbl)
                .selected(active)
                .h(22.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.pill)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
                .border(1.0, if active { c.line_strong } else { c.line })
                .animate(quick(t))
                .child(
                    text(*lbl)
                        .font_size(scaled(t, 11.0))
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref cb) = self.on_preset {
                let f = Rc::clone(cb);
                b = b.on_press_with(move |s, a| f(s, a, i));
            }
            presets = presets.child(pressable(t, b, false).focus_ring(Color::TRANSPARENT));
        }

        let mut dsl_pane = col()
            .w(0.0)
            .grow(1.0)
            .pad(10.0)
            .gap(4.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text("GenUI stream")
                            .font_size(scaled(t, 11.0))
                            .weight(t.text.weight.semibold)
                            .color(c.text_muted)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("~{approx_tokens} tok"))
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.accent),
                    ),
            );
        for line in self.dsl.lines() {
            dsl_pane = dsl_pane.child(
                text(line.to_string())
                    .family(Family::Mono)
                    .font_size(scaled(t, 11.0))
                    .color(c.text_body),
            );
        }

        let mut rendered = col()
            .w(0.0)
            .grow(1.15)
            .pad(12.0)
            .gap(8.0)
            .fill(c.raised)
            .border(1.0, c.line_strong)
            .radius(t.radii.medium)
            .child(
                text("Rendered native UI")
                    .font_size(scaled(t, 11.0))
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
                        row()
                            .w_full()
                            .pad(10.0)
                            .align(Align::Center)
                            .gap(8.0)
                            .fill(c.sunken)
                            .border(1.0, c.line)
                            .radius(t.radii.small)
                            .child(
                                col()
                                    .grow(1.0)
                                    .gap(1.0)
                                    .child(
                                        text(label).font_size(scaled(t, 11.0)).color(c.text_muted),
                                    )
                                    .child(
                                        text(value)
                                            .family(Family::Mono)
                                            .font_size(scaled(t, 17.0))
                                            .weight(t.text.weight.bold)
                                            .color(c.text_strong),
                                    ),
                            )
                            .child(
                                row()
                                    .h(20.0)
                                    .pad_xy(7.0, 0.0)
                                    .center()
                                    .radius(t.radii.pill)
                                    .fill(tone_tint(t, Tone::Success))
                                    .child(
                                        text(delta)
                                            .family(Family::Mono)
                                            .font_size(scaled(t, 11.0))
                                            .weight(t.text.weight.semibold)
                                            .color(tone_ink(t, Tone::Success)),
                                    ),
                            ),
                    );
                }
                GenBlock::Callout { tone, text: msg } => {
                    rendered = rendered.child(
                        row()
                            .w_full()
                            .pad_xy(10.0, 7.0)
                            .gap(8.0)
                            .align(Align::Center)
                            .fill(tone_tint(t, tone))
                            .border(1.0, tone_color(t, tone).with_alpha(0.4))
                            .radius(t.radii.small)
                            .child(
                                icon(Builtin::CircleCheck)
                                    .size(13.0)
                                    .color(tone_ink(t, tone))
                                    .into(),
                            )
                            .child(
                                text(msg)
                                    .font_size(scaled(t, 11.0))
                                    .color(tone_ink(t, tone)),
                            ),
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
                                    .font_size(scaled(t, 11.0))
                                    .color(c.text_muted)
                                    .grow(1.0),
                            )
                            .child(
                                text(v)
                                    .family(Family::Mono)
                                    .font_size(scaled(t, 11.0))
                                    .color(c.text_strong),
                            ),
                    );
                }
                GenBlock::Actions { primary, secondary } => {
                    let mut p_btn = row()
                        .key(format!("{}:act:{i}:p", self.key))
                        .role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .label(primary.clone())
                        .h(28.0)
                        .pad_xy(12.0, 0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(c.accent)
                        .hover_fill(hover_surface(t, c.accent))
                        .animate(quick(t))
                        .child(
                            text(primary.clone())
                                .font_size(scaled(t, 11.0))
                                .weight(t.text.weight.semibold)
                                .color(c.on_accent),
                        );
                    let mut s_btn = row()
                        .key(format!("{}:act:{i}:s", self.key))
                        .role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .label(secondary.clone())
                        .h(28.0)
                        .pad_xy(10.0, 0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(c.sunken)
                        .hover_fill(hover_surface(t, c.sunken))
                        .border(1.0, c.line)
                        .animate(quick(t))
                        .child(
                            text(secondary.clone())
                                .font_size(scaled(t, 11.0))
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        );
                    if let Some(ref cb) = self.on_action {
                        let f1 = Rc::clone(cb);
                        p_btn = p_btn.on_press_with(move |s, a| f1(s, a, primary.clone()));
                        let f2 = Rc::clone(cb);
                        s_btn = s_btn.on_press_with(move |s, a| f2(s, a, secondary.clone()));
                    }
                    rendered = rendered.child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .child(pressable(t, p_btn, false).focus_ring(Color::TRANSPARENT))
                            .child(pressable(t, s_btn, false).focus_ring(Color::TRANSPARENT)),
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
                list = list.child(el().w_full().h(1.0).fill(c.line));
            }
            let mut chips = wrap_row().gap(4.0);
            for sc in task.scopes {
                chips = chips.child(
                    row()
                        .h(16.0)
                        .pad_xy(6.0, 0.0)
                        .center()
                        .radius(t.radii.pill)
                        .fill(c.sunken)
                        .border(1.0, c.line)
                        .child(
                            text(sc)
                                .family(Family::Mono)
                                .font_size(scaled(t, 11.0))
                                .color(c.text_muted),
                        ),
                );
            }
            let mut btn = row()
                .key(format!("{}:t:{}", self.key, task.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(if task.approved {
                    "Pause task"
                } else {
                    "Approve scope"
                })
                .w(84.0)
                .shrink(0.0)
                .h(24.0)
                .center()
                .radius(t.radii.small)
                .fill(if task.approved {
                    tone_tint(t, Tone::Success)
                } else {
                    c.accent
                })
                .hover_fill(if task.approved {
                    tone_tint(t, Tone::Success)
                } else {
                    hover_surface(t, c.accent)
                })
                .animate(quick(t))
                .child(
                    text(if task.approved { "Running" } else { "Allow" })
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.semibold)
                        .color(if task.approved {
                            tone_ink(t, Tone::Success)
                        } else {
                            c.on_accent
                        }),
                );
            if let Some(ref cb) = self.on_toggle {
                let f = Rc::clone(cb);
                let id = task.id;
                btn = btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }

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
                                    .font_size(scaled(t, 12.0))
                                    .weight(t.text.weight.semibold)
                                    .color(c.text_strong),
                            )
                            .child(chips),
                    )
                    .child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT)),
            );
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Local coworker queue")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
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

        let mut vp_btn = row()
            .key(format!("{}:vp", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Toggle viewport")
            .h(24.0)
            .pad_xy(9.0, 0.0)
            .center()
            .radius(t.radii.small)
            .fill(c.sunken)
            .hover_fill(hover_surface(t, c.sunken))
            .pressed_fill(held(t))
            .border(1.0, c.line)
            .animate(quick(t))
            .child(
                text(if self.mobile {
                    "Mobile 390px"
                } else {
                    "Desktop 1280px"
                })
                .family(Family::Mono)
                .font_size(scaled(t, 11.0))
                .color(c.text_strong),
            );
        if let Some(cb) = self.on_toggle_viewport {
            vp_btn = vp_btn.on_press_with(move |s, a| cb(s, a));
        }

        let mut frame = el()
            .size(stage_w, stage_h)
            .fill(c.sunken)
            .border(1.0, c.line_strong)
            .radius(t.radii.medium)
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
                .pressed_scale(crate::look::PRESS_SCALE)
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
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.bold)
                        .color(if active { c.on_accent } else { c.accent }),
                );
            if let Some(ref cb) = self.on_select_pin {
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
            row()
                .w_full()
                .pad_xy(10.0, 7.0)
                .gap(8.0)
                .align(Align::Center)
                .fill(c.sunken)
                .border(1.0, c.line)
                .radius(t.radii.small)
                .child(
                    text(format!("#{} {}", p.number, p.author))
                        .font_size(scaled(t, 11.0))
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(p.comment.clone())
                        .font_size(scaled(t, 11.0))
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
                            .font_size(scaled(t, 11.5))
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(pressable(t, vp_btn, false).focus_ring(Color::TRANSPARENT)),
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
