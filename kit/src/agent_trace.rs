//! Collapsible agent execution trace timeline: [`TraceTimeline`], [`TraceStep`], [`TraceStatus`],
//! and [`TraceTimelineLabels`].
//!
//! Renders an ordered sequence of agent steps along a vertical rail with semantic status icons,
//! optional summaries and durations, expandable detail lines, and linked [`SourceCitation`] chips.
//! Every user-visible word is supplied by the caller through [`TraceTimelineLabels`] or step data.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text, wrap_row,
};

use crate::agent_ui::{SourceCitation, pulse_dot};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{
    Handler, Press, Pressing, disclosure_body, held, hover, pressable, quick, tone_color, tone_ink,
    tone_tint,
};
use crate::progress::Spinner;
use crate::tag::{Tag, TagSize};

/// Execution state of one [`TraceStep`] in a [`TraceTimeline`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TraceStatus {
    /// Queued and not yet started.
    #[default]
    Pending,
    /// Actively executing.
    Running,
    /// Completed successfully.
    Done,
    /// Terminated with an error.
    Failed,
    /// Bypassed without running.
    Skipped,
}

impl TraceStatus {
    /// Semantic [`Tone`] paired with this status.
    pub fn tone(self) -> Tone {
        match self {
            TraceStatus::Pending => Tone::Neutral,
            TraceStatus::Running => Tone::Accent,
            TraceStatus::Done => Tone::Success,
            TraceStatus::Failed => Tone::Danger,
            TraceStatus::Skipped => Tone::Warning,
        }
    }

    /// Vector icon paired with this status.
    pub fn icon(self) -> Builtin {
        match self {
            TraceStatus::Pending => Builtin::Circle,
            TraceStatus::Running => Builtin::CircleDot,
            TraceStatus::Done => Builtin::CircleCheck,
            TraceStatus::Failed => Builtin::CircleAlert,
            TraceStatus::Skipped => Builtin::CircleMinus,
        }
    }
}

/// Caller-supplied words for a [`TraceTimeline`] (the kit carries no strings of its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TraceTimelineLabels {
    /// Accessible name and optional panel heading.
    pub heading: String,
    /// Status word for [`TraceStatus::Pending`].
    pub pending: String,
    /// Status word for [`TraceStatus::Running`].
    pub running: String,
    /// Status word for [`TraceStatus::Done`].
    pub done: String,
    /// Status word for [`TraceStatus::Failed`].
    pub failed: String,
    /// Status word for [`TraceStatus::Skipped`].
    pub skipped: String,
    /// Action word for expanding a collapsed step.
    pub expand: String,
    /// Action word for collapsing an expanded step.
    pub collapse: String,
}

impl TraceTimelineLabels {
    /// Returns the caller-supplied word for `status`.
    pub fn status(&self, status: TraceStatus) -> &str {
        match status {
            TraceStatus::Pending => &self.pending,
            TraceStatus::Running => &self.running,
            TraceStatus::Done => &self.done,
            TraceStatus::Failed => &self.failed,
            TraceStatus::Skipped => &self.skipped,
        }
    }
}

/// One step in a [`TraceTimeline`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceStep {
    /// Stable identifier used for keys and toggle callbacks.
    pub id: String,
    /// Short title describing what the step did.
    pub title: String,
    /// Current execution status.
    pub status: TraceStatus,
    /// Optional one-line summary shown beneath the title.
    pub summary: Option<String>,
    /// Optional formatted elapsed duration (e.g. `"420 ms"`).
    pub elapsed: Option<String>,
    /// Expandable detail lines revealed when [`TraceStep::expanded`] is `true`.
    pub details: Vec<String>,
    /// Linked source citations rendered as `(index, title)` chips when expanded.
    pub sources: Vec<(usize, String)>,
    /// Whether the step's detail body is currently expanded.
    pub expanded: bool,
}

impl TraceStep {
    /// Creates a step with `id`, `title`, and `status`.
    pub fn new(id: impl Into<String>, title: impl Into<String>, status: TraceStatus) -> TraceStep {
        TraceStep {
            id: id.into(),
            title: title.into(),
            status,
            summary: None,
            elapsed: None,
            details: Vec::new(),
            sources: Vec::new(),
            expanded: false,
        }
    }

    /// Attaches a concise summary shown under the step title.
    pub fn summary(mut self, text: impl Into<String>) -> Self {
        self.summary = Some(text.into());
        self
    }

    /// Attaches a formatted duration string (e.g. `"1.4 s"`).
    pub fn elapsed(mut self, duration: impl Into<String>) -> Self {
        self.elapsed = Some(duration.into());
        self
    }

    /// Sets expandable detail lines shown when the step is open.
    pub fn details(mut self, lines: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.details = lines.into_iter().map(Into::into).collect();
        self
    }

    /// Sets linked `(index, title)` source citation chips shown when the step is open.
    pub fn sources(mut self, items: impl IntoIterator<Item = (usize, impl Into<String>)>) -> Self {
        self.sources = items.into_iter().map(|(i, t)| (i, t.into())).collect();
        self
    }

    /// Sets whether the step starts expanded.
    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = open;
        self
    }
}

/// Callback invoked when a source citation chip inside a trace step is activated.
type OpenSourceHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, usize)>;

/// Collapsible agent execution trace timeline.
///
/// Renders each [`TraceStep`] with a semantic status indicator connected by a vertical rail,
/// expandable detail lines, and linked [`SourceCitation`] chips.
///
/// Keys emitted:
/// - `<key>` — root region
/// - `<key>:step:<id>` — step header button
/// - `<key>:step:<id>:src:<idx>` — linked source citation chip
pub struct TraceTimeline<S> {
    key: Key,
    steps: Vec<TraceStep>,
    labels: TraceTimelineLabels,
    title: Option<String>,
    compact: bool,
    on_toggle_step: Option<Handler<S, String>>,
    on_open_source: Option<OpenSourceHandler<S>>,
}

impl<S: 'static> TraceTimeline<S> {
    /// Creates a trace timeline from `steps` and caller-supplied `labels`.
    pub fn new(
        key: impl Into<Key>,
        steps: impl IntoIterator<Item = TraceStep>,
        labels: TraceTimelineLabels,
    ) -> TraceTimeline<S> {
        TraceTimeline {
            key: key.into(),
            steps: steps.into_iter().collect(),
            labels,
            title: None,
            compact: false,
            on_toggle_step: None,
            on_open_source: None,
        }
    }

    /// Sets an explicit visible title over the timeline (defaults to `labels.heading`).
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Uses tighter spacing when `true`.
    pub fn compact(mut self, on: bool) -> Self {
        self.compact = on;
        self
    }

    /// Invoked with the step's `id` when a step header is toggled.
    pub fn on_toggle_step(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_step = Some(Rc::new(f));
        self
    }

    /// Invoked with `(step_id, source_index)` when a linked source citation chip is activated.
    pub fn on_open_source(mut self, f: impl Fn(&mut S, &mut Act, String, usize) + 'static) -> Self {
        self.on_open_source = Some(Rc::new(f));
        self
    }

    /// Builds the trace timeline element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let pad = if self.compact {
            t.spacing.s2
        } else {
            t.spacing.s3
        };
        let heading = self.title.unwrap_or_else(|| self.labels.heading.clone());
        let total = self.steps.len();
        let done_count = self
            .steps
            .iter()
            .filter(|s| s.status == TraceStatus::Done)
            .count();

        let mut root = card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(heading.clone())
            .w_full()
            .pad(pad)
            .gap(if self.compact {
                t.spacing.s1
            } else {
                t.spacing.s2
            });

        if !heading.is_empty() {
            root = root.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        icon(Builtin::ListChecks)
                            .size(14.0)
                            .color(c.accent)
                            .el()
                            .shrink(0.0),
                    )
                    .child(
                        text(heading)
                            .role(Role::Heading)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0)
                            .min_w(0.0)
                            .max_lines(1),
                    )
                    .child(
                        text(format!("{done_count}/{total}"))
                            .key(format!("{k}:count"))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .wrap(false),
                    ),
            );
        }

        let mut list = col().role(Role::List).w_full().gap(0.0);
        for (idx, step) in self.steps.into_iter().enumerate() {
            let is_last = idx + 1 == total;
            let step_key = format!("{k}:step:{}", step.id);
            let tone = step.status.tone();
            let status_word = self.labels.status(step.status);
            let has_body = !step.details.is_empty() || !step.sources.is_empty();
            let interactive = has_body || self.on_toggle_step.is_some();

            let mark = match step.status {
                TraceStatus::Running => Spinner::new(format!("{step_key}:spin"), status_word)
                    .size(14.0)
                    .tone(Tone::Accent)
                    .build(cx),
                TraceStatus::Pending => pulse_dot(&format!("{step_key}:dot"), c.text_muted, 6.0),
                _ => icon(step.status.icon())
                    .size(15.0)
                    .color(tone_color(t, tone))
                    .el(),
            };

            let mut rail = col()
                .w(t.spacing.s4 + t.spacing.s1)
                .shrink(0.0)
                .align(Align::Center)
                .pad_edges(weft::Edges {
                    top: (t.spacing.s1 + t.spacing.s2) * 0.5,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .child(
                    el().size(t.spacing.s4, t.spacing.s4)
                        .shrink(0.0)
                        .center()
                        .a11y_hidden(true)
                        .child(mark),
                );
            if !is_last {
                rail = rail.child(
                    el().w(1.5)
                        .grow(1.0)
                        .min_h((t.spacing.s2 + t.spacing.s3) * 0.5)
                        .fill(if step.status == TraceStatus::Done {
                            tone_color(t, Tone::Success).with_alpha(0.35)
                        } else {
                            c.line
                        }),
                );
            }

            let mut title_col = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.5).child(
                text(step.title.clone())
                    .font_size(t.text.sm.size)
                    .weight(if step.status == TraceStatus::Running {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(if step.status == TraceStatus::Skipped {
                        c.text_muted
                    } else {
                        c.text_strong
                    })
                    .max_lines(2),
            );
            if let Some(summary) = &step.summary {
                title_col = title_col.child(
                    text(summary.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .max_lines(2),
                );
            }

            let mut header_row = row()
                .key(step_key.clone())
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .pad_xy(
                    t.spacing.s2,
                    if self.compact {
                        t.spacing.s1
                    } else {
                        (t.spacing.s1 + t.spacing.s2) * 0.5
                    },
                )
                .radius(t.radii.small)
                .fill(if step.expanded && has_body {
                    tone_tint(t, tone)
                } else {
                    Color::TRANSPARENT
                })
                .animate(quick(t))
                .child(title_col);

            if let Some(elapsed) = &step.elapsed {
                header_row = header_row.child(
                    text(elapsed.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false)
                        .shrink(0.0),
                );
            }
            if !status_word.is_empty() {
                header_row = header_row.child(
                    Tag::new(status_word.to_string())
                        .tone(tone)
                        .size(TagSize::Small)
                        .build(cx),
                );
            }
            if has_body {
                header_row = header_row.child(
                    icon(if step.expanded {
                        Builtin::ChevronDown
                    } else {
                        Builtin::ChevronRight
                    })
                    .size(13.0)
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0)
                    .a11y_hidden(true),
                );
            }

            let header_el = if interactive {
                let mut btn = header_row
                    .role(Role::Button)
                    .label(step.title.clone())
                    .value_text(status_word.to_string())
                    .expanded(step.expanded)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Card);
                if let Some(cb) = &self.on_toggle_step {
                    let f = Rc::clone(cb);
                    let id = step.id.clone();
                    btn = btn.on_press_with(move |s, a| f(s, a, id.clone()));
                }
                pressable(t, btn, false)
            } else {
                header_row.label(step.title.clone())
            };

            let body = (step.expanded && has_body).then(|| {
                let mut content = col().w_full().gap(t.spacing.s2).pad_edges(weft::Edges {
                    top: t.spacing.s1,
                    right: t.spacing.s2,
                    bottom: t.spacing.s2,
                    left: t.spacing.s2,
                });
                if !step.details.is_empty() {
                    let mut box_el = col()
                        .w_full()
                        .gap(t.spacing.s1 * 0.75)
                        .pad(t.spacing.s2)
                        .fill(c.sunken)
                        .radius(t.radii.small)
                        .border(1.0, c.line);
                    for (li, line) in step.details.iter().enumerate() {
                        box_el = box_el.child(
                            text(line.clone())
                                .key(format!("{step_key}:line:{li}"))
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(if step.status == TraceStatus::Failed {
                                    tone_ink(t, Tone::Danger)
                                } else {
                                    c.text_body
                                }),
                        );
                    }
                    content = content.child(box_el);
                }
                if !step.sources.is_empty() {
                    let mut chips = wrap_row().w_full().gap(t.spacing.s1);
                    for (src_idx, src_title) in &step.sources {
                        let mut chip = SourceCitation::new(
                            format!("{step_key}:src:{src_idx}"),
                            *src_idx,
                            src_title.clone(),
                        );
                        if let Some(cb) = &self.on_open_source {
                            let f = Rc::clone(cb);
                            let sid = step.id.clone();
                            let sidx = *src_idx;
                            chip = chip.on_press(move |s, a| f(s, a, sid.clone(), sidx));
                        }
                        chips = chips.child(chip.build(cx));
                    }
                    content = content.child(chips);
                }
                content
            });

            let step_body = col()
                .grow(1.0)
                .min_w(0.0)
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: 0.0,
                    bottom: if is_last { 0.0 } else { t.spacing.s1 },
                    left: 0.0,
                })
                .child(header_el)
                .child(disclosure_body(step_key, t, body));

            list = list.child(
                row()
                    .role(Role::ListItem)
                    .w_full()
                    .align(Align::Stretch)
                    .gap(t.spacing.s2)
                    .child(rail)
                    .child(step_body),
            );
        }

        root.child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_status_tones_and_labels() {
        let labels = TraceTimelineLabels {
            pending: "Pending".into(),
            running: "Running".into(),
            done: "Done".into(),
            failed: "Failed".into(),
            skipped: "Skipped".into(),
            ..TraceTimelineLabels::default()
        };
        assert_eq!(labels.status(TraceStatus::Done), "Done");
        assert_eq!(TraceStatus::Failed.tone(), Tone::Danger);
        assert_eq!(TraceStatus::Running.tone(), Tone::Accent);
        assert_eq!(TraceStatus::Skipped.tone(), Tone::Warning);
    }
}
