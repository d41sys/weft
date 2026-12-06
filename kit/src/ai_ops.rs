//! AI operations, evaluation, and citation components inspired by shadcn AI Elements and
//! affectUI:
//! [`ContextMeter`], [`CheckpointBar`], [`AutonomyDial`], [`AgentHandoffCard`],
//! [`TestResultsPanel`], and [`InlineCitationCard`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Family, Key, KeyEvent, Role, col, el, icon, row,
    text, wrap_row,
};

use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::look::{
    Action, Handler, collapse_exit, control_border, gentle, held, held_surface, hover,
    hover_selected, hover_surface, pressable, quick, reveal_slip, selected_fill, slip_spring,
    tone_color, tone_ink, tone_tint,
};

// ---------------------------------------------------------------------------
// 1. ContextMeter (LLM Context-Window Token Breakdown + Attached File Pills)
// ---------------------------------------------------------------------------

/// One category slice inside [`ContextMeter`] (e.g. System, Tools, Files, History).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextSegment {
    /// Human-readable category label.
    pub label: String,
    /// Token count consumed by this segment.
    pub tokens: u32,
    /// Semantic tone used for the stacked bar slice and legend swatch.
    pub tone: Tone,
}

impl ContextSegment {
    /// Creates a new context-window segment.
    pub fn new(label: impl Into<String>, tokens: u32, tone: Tone) -> ContextSegment {
        ContextSegment {
            label: label.into(),
            tokens,
            tone,
        }
    }
}

/// One removable context attachment shown inside [`ContextMeter`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextAttachment {
    /// Stable identifier passed back to `on_remove`.
    pub id: String,
    /// File or resource name (e.g. `"shader.wgsl"`).
    pub name: String,
    /// Estimated token footprint.
    pub tokens: u32,
}

impl ContextAttachment {
    /// Creates a context attachment pill.
    pub fn new(id: impl Into<String>, name: impl Into<String>, tokens: u32) -> ContextAttachment {
        ContextAttachment {
            id: id.into(),
            name: name.into(),
            tokens,
        }
    }
}

/// Computes context-window utilization percentage in `0.0..=100.0`.
pub fn context_utilization_pct(used: u32, capacity: u32) -> f32 {
    if capacity == 0 {
        return 0.0;
    }
    ((used as f32 / capacity as f32) * 100.0).clamp(0.0, 100.0)
}

/// Formats a token count concisely (`"12.4k"` or `"840"`).
pub fn fmt_tokens(tokens: u32) -> String {
    if tokens >= 1_000 {
        format!("{:.1}k", tokens as f32 / 1_000.0)
    } else {
        tokens.to_string()
    }
}

/// Stacked LLM context-window budget meter with per-category breakdown and removable context pills.
pub struct ContextMeter<S> {
    key: Key,
    model_name: String,
    capacity: u32,
    segments: Vec<ContextSegment>,
    attachments: Vec<ContextAttachment>,
    on_remove: Option<Handler<S, String>>,
    on_compact: Option<Action<S>>,
}

impl<S: 'static> ContextMeter<S> {
    /// Creates a context-window meter for `model_name` with token limit `capacity`.
    pub fn new(
        key: impl Into<Key>,
        model_name: impl Into<String>,
        capacity: u32,
        segments: impl IntoIterator<Item = ContextSegment>,
    ) -> ContextMeter<S> {
        ContextMeter {
            key: key.into(),
            model_name: model_name.into(),
            capacity: capacity.max(1),
            segments: segments.into_iter().collect(),
            attachments: Vec::new(),
            on_remove: None,
            on_compact: None,
        }
    }

    /// Sets the removable context attachment pills rendered beneath the breakdown bar.
    pub fn attachments(mut self, items: impl IntoIterator<Item = ContextAttachment>) -> Self {
        self.attachments = items.into_iter().collect();
        self
    }

    /// Called with an attachment `id` when its remove button is pressed.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks the compact-context button.
    pub fn on_compact(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_compact = Some(Rc::new(f));
        self
    }

    /// Builds the context-meter element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let seg_sum: u32 = self.segments.iter().map(|s| s.tokens).sum();
        let att_sum: u32 = self.attachments.iter().map(|a| a.tokens).sum();
        let total_used = seg_sum.saturating_add(att_sum);
        let pct = context_utilization_pct(total_used, self.capacity);

        let status_tone = if pct >= 90.0 {
            Tone::Danger
        } else if pct >= 75.0 {
            Tone::Warning
        } else {
            Tone::Success
        };

        let mut header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(icon(Builtin::Brain).size(15.0).color(c.accent).el())
            .child(
                text(self.model_name)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                row()
                    .pad_xy(8.0, 2.0)
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, status_tone))
                    .child(
                        text(format!("{pct:.0}% used"))
                            .font_size(11.0)
                            .weight(t.text.weight.medium)
                            .color(tone_ink(t, status_tone)),
                    ),
            )
            .child(el().grow(1.0))
            .child(
                text(format!(
                    "{} / {} tokens",
                    fmt_tokens(total_used),
                    fmt_tokens(self.capacity)
                ))
                .family(Family::Mono)
                .font_size(11.5)
                .color(c.text_muted),
            );

        if let Some(on_compact) = self.on_compact {
            let btn = pressable(
                t,
                row()
                    .key(format!("{k}-compact"))
                    .role(Role::Button)
                    .label("Compact context")
                    .align(Align::Center)
                    .gap(5.0)
                    .pad_xy(10.0, 5.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .hover_fill(hover_surface(t, c.sunken))
                    .pressed_fill(held_surface(t, c.sunken))
                    .border(1.0, control_border(t))
                    .animate(quick(t))
                    .child(icon(Builtin::Shrink).size(12.0).color(c.text_body).el())
                    .child(
                        text("Compact")
                            .font_size(11.5)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .on_press_with(move |s, a| on_compact(s, a)),
                false,
            );
            header = header.child(btn);
        }

        // Stacked breakdown track (flex grow proportions animated smoothly)
        let mut bar_track = row()
            .w_full()
            .h(10.0)
            .radius(t.radii.pill)
            .fill(c.sunken)
            .border(1.0, c.line)
            .clip()
            .gap(1.5);

        let denom = self.capacity.max(total_used).max(1) as f32;
        for (idx, seg) in self.segments.iter().enumerate() {
            let frac = (seg.tokens as f32 / denom).clamp(0.0, 1.0);
            if frac > 0.002 {
                let fill = if seg.tone == Tone::Neutral {
                    c.text_muted.with_alpha(0.55)
                } else {
                    tone_color(t, seg.tone)
                };
                bar_track = bar_track.child(
                    el().key(format!("{k}-seg-{idx}"))
                        .h_full()
                        .grow(frac)
                        .fill(fill)
                        .animate(gentle(t)),
                );
            }
        }
        if att_sum > 0 {
            let att_frac = (att_sum as f32 / denom).clamp(0.0, 1.0);
            bar_track = bar_track.child(
                el().key(format!("{k}-seg-att"))
                    .h_full()
                    .grow(att_frac)
                    .fill(c.accent.mix(c.success, 0.45))
                    .animate(gentle(t)),
            );
        }
        let free_frac = (1.0 - (total_used as f32 / denom)).max(0.0);
        if free_frac > 0.001 {
            bar_track = bar_track.child(el().h_full().grow(free_frac));
        }

        // Legend row
        let mut legend = wrap_row().w_full().gap(12.0).align(Align::Center);
        for seg in &self.segments {
            let dot_col = if seg.tone == Tone::Neutral {
                c.text_muted
            } else {
                tone_color(t, seg.tone)
            };
            legend = legend.child(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(el().size(8.0, 8.0).radius(t.radii.pill).fill(dot_col))
                    .child(text(seg.label.clone()).font_size(11.5).color(c.text_body))
                    .child(
                        text(fmt_tokens(seg.tokens))
                            .family(Family::Mono)
                            .font_size(11.0)
                            .color(c.text_muted),
                    ),
            );
        }

        let mut root = col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(header)
            .child(bar_track)
            .child(legend);

        if !self.attachments.is_empty() {
            let mut pills = wrap_row().w_full().gap(8.0).align(Align::Center);
            for att in self.attachments {
                let att_id = att.id.clone();
                let on_rm = self.on_remove.clone();
                let mut pill = row()
                    .key(format!("{k}-att-{}", att.id))
                    .align(Align::Center)
                    .gap(6.0)
                    .pad_xy(10.0, 5.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .hover_fill(hover_surface(t, c.sunken))
                    .animate(quick(t))
                    .child(icon(Builtin::File).size(12.0).color(c.text_muted).el())
                    .child(
                        text(att.name)
                            .family(Family::Mono)
                            .font_size(11.5)
                            .color(c.text_strong),
                    )
                    .child(
                        text(fmt_tokens(att.tokens))
                            .family(Family::Mono)
                            .font_size(11.0)
                            .color(c.text_muted),
                    );
                if let Some(rm) = on_rm {
                    let id_c = att_id.clone();
                    pill = pressable(
                        t,
                        pill.role(Role::Button)
                            .label(format!("Remove context file {att_id}"))
                            .child(icon(Builtin::Close).size(11.0).color(c.text_muted).el())
                            .on_press_with(move |s, a| rm(s, a, id_c.clone())),
                        false,
                    );
                }
                pills = pills.child(pill);
            }
            root = root.child(el().w_full().h(1.0).fill(c.line)).child(pills);
        }

        root
    }
}

// ---------------------------------------------------------------------------
// 2. CheckpointBar (Agent Checkpoint Timeline & Rewind Bar)
// ---------------------------------------------------------------------------

/// One snapshot entry in [`CheckpointBar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointEntry {
    /// Stable revision identifier (e.g. `"cp-3"`).
    pub id: String,
    /// Short revision badge (e.g. `"r3"`).
    pub rev: String,
    /// Human-readable step summary.
    pub summary: String,
    /// Relative or wall-clock time label.
    pub timestamp: String,
    /// Number of files modified at this checkpoint.
    pub files_changed: u32,
    /// Lines added.
    pub additions: u32,
    /// Lines removed.
    pub deletions: u32,
}

impl CheckpointEntry {
    /// Creates a checkpoint timeline entry.
    pub fn new(
        id: impl Into<String>,
        rev: impl Into<String>,
        summary: impl Into<String>,
        timestamp: impl Into<String>,
        files_changed: u32,
        additions: u32,
        deletions: u32,
    ) -> CheckpointEntry {
        CheckpointEntry {
            id: id.into(),
            rev: rev.into(),
            summary: summary.into(),
            timestamp: timestamp.into(),
            files_changed,
            additions,
            deletions,
        }
    }
}

/// Formats a concise file/diff summary for a checkpoint entry.
pub fn checkpoint_delta_summary(cp: &CheckpointEntry) -> String {
    let file_word = if cp.files_changed == 1 {
        "file"
    } else {
        "files"
    };
    format!(
        "{} {file_word}, +{} / -{}",
        cp.files_changed, cp.additions, cp.deletions
    )
}

/// Interactive agent checkpoint selector with revision pills and spring-animated rewind action.
pub struct CheckpointBar<S> {
    key: Key,
    checkpoints: Vec<CheckpointEntry>,
    active_id: String,
    on_select: Option<Handler<S, String>>,
    on_restore: Option<Handler<S, String>>,
}

impl<S: 'static> CheckpointBar<S> {
    /// Creates a checkpoint timeline bar with `active_id` selected.
    pub fn new(
        key: impl Into<Key>,
        checkpoints: impl IntoIterator<Item = CheckpointEntry>,
        active_id: impl Into<String>,
    ) -> CheckpointBar<S> {
        CheckpointBar {
            key: key.into(),
            checkpoints: checkpoints.into_iter().collect(),
            active_id: active_id.into(),
            on_select: None,
            on_restore: None,
        }
    }

    /// Called when the user selects a checkpoint pill.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the user presses the Restore button for the active checkpoint.
    pub fn on_restore(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_restore = Some(Rc::new(f));
        self
    }

    /// Builds the checkpoint timeline bar.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let active = self
            .checkpoints
            .iter()
            .find(|cp| cp.id == self.active_id)
            .or_else(|| self.checkpoints.last())
            .cloned();

        let mut rail = wrap_row().w_full().align(Align::Center).gap(6.0);
        for (idx, cp) in self.checkpoints.iter().enumerate() {
            let is_active = active.as_ref().is_some_and(|a| a.id == cp.id);
            let cp_id = cp.id.clone();
            let on_sel = self.on_select.clone();

            let mut pill = row()
                .key(format!("{k}-cp-{}", cp.id))
                .role(Role::Button)
                .label(format!("Checkpoint {} {}", cp.rev, cp.summary))
                .selected(is_active)
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(10.0, 6.0)
                .radius(t.radii.medium)
                .fill(if is_active { c.accent } else { c.sunken })
                .hover_fill(if is_active {
                    c.accent.mix(Color::WHITE, 0.08)
                } else {
                    hover_surface(t, c.sunken)
                })
                .border(1.0, if is_active { c.accent } else { c.line })
                .animate(slip_spring())
                .child(
                    icon(Builtin::GitFork)
                        .size(12.0)
                        .color(if is_active { c.on_accent } else { c.text_muted })
                        .el(),
                )
                .child(
                    text(cp.rev.clone())
                        .family(Family::Mono)
                        .font_size(11.5)
                        .weight(t.text.weight.semibold)
                        .color(if is_active {
                            c.on_accent
                        } else {
                            c.text_strong
                        }),
                )
                .child(
                    text(cp.timestamp.clone())
                        .font_size(11.0)
                        .color(if is_active {
                            c.on_accent.with_alpha(0.85)
                        } else {
                            c.text_muted
                        }),
                );

            if let Some(sel) = on_sel {
                pill = pill.on_press_with(move |s, a| sel(s, a, cp_id.clone()));
            }
            rail = rail.child(pressable(t, pill, false));

            if idx + 1 < self.checkpoints.len() {
                rail = rail.child(el().w(14.0).h(1.5).fill(c.line_strong));
            }
        }

        if !self.checkpoints.is_empty() {
            let ids: Vec<String> = self.checkpoints.iter().map(|cp| cp.id.clone()).collect();
            let keys: Vec<String> = ids.iter().map(|id| format!("{k}-cp-{id}")).collect();
            let choices: Vec<Choice> = ids.iter().map(|id| Choice::new(id.clone())).collect();
            let active_idx = active
                .as_ref()
                .and_then(|a| ids.iter().position(|id| id == &a.id))
                .unwrap_or(0);
            let from = (0..keys.len())
                .find(|&i| cx.is_focused(&keys[i]))
                .unwrap_or(active_idx);
            let on_sel = self.on_select.clone();
            rail = rail.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                if let Some(ref cb) = on_sel {
                    cb(s, a, ids[to].clone());
                }
                a.focus(keys[to].clone());
                true
            });
        }

        let mut root = col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(icon(Builtin::Clock).size(14.0).color(c.text_muted).el())
                    .child(
                        text("Agent checkpoints")
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(el().grow(1.0))
                    .child(
                        text(format!("{} snapshots", self.checkpoints.len()))
                            .font_size(11.5)
                            .color(c.text_muted),
                    ),
            )
            .child(rail);

        if let Some(cp) = active {
            let cp_id = cp.id.clone();
            let mut detail = row()
                .key(format!("{k}-detail-{}", cp.id))
                .w_full()
                .align(Align::Center)
                .pad_xy(12.0, 10.0)
                .gap(12.0)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line)
                .enter(reveal_slip(4.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(
                            text(cp.summary.clone())
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .child(
                            text(checkpoint_delta_summary(&cp))
                                .family(Family::Mono)
                                .font_size(11.5)
                                .color(c.text_muted),
                        ),
                );

            if let Some(on_restore) = self.on_restore {
                let btn = pressable(
                    t,
                    row()
                        .key(format!("{k}-restore"))
                        .role(Role::Button)
                        .label(format!("Restore {}", cp.rev))
                        .align(Align::Center)
                        .gap(6.0)
                        .pad_xy(12.0, 7.0)
                        .radius(t.radii.medium)
                        .fill(c.raised)
                        .hover_fill(hover_surface(t, c.raised))
                        .pressed_fill(held_surface(t, c.raised))
                        .border(1.0, control_border(t))
                        .animate(quick(t))
                        .child(icon(Builtin::RotateCcw).size(13.0).color(c.accent).el())
                        .child(
                            text(format!("Restore {}", cp.rev))
                                .font_size(12.0)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .on_press_with(move |s, a| on_restore(s, a, cp_id.clone())),
                    false,
                );
                detail = detail.child(btn);
            }

            root = root.child(detail);
        }

        root
    }
}

// ---------------------------------------------------------------------------
// 3. AutonomyDial (Multi-Level Agent Autonomy & Permissions Selector)
// ---------------------------------------------------------------------------

/// Agent autonomy posture level for [`AutonomyDial`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutonomyLevel {
    /// Ask before every edit or command.
    AskAlways = 0,
    /// Auto-apply local edits; ask before running commands or git writes.
    SafeEdits = 1,
    /// Edit and run local tests automatically; ask before remote pushes.
    Supervised = 2,
    /// Full autonomous execution within the workspace sandbox.
    Autonomous = 3,
}

impl AutonomyLevel {
    /// All four autonomy levels in ascending order.
    pub const ALL: [AutonomyLevel; 4] = [
        AutonomyLevel::AskAlways,
        AutonomyLevel::SafeEdits,
        AutonomyLevel::Supervised,
        AutonomyLevel::Autonomous,
    ];

    /// Short display title for the level.
    pub fn label(self) -> &'static str {
        match self {
            AutonomyLevel::AskAlways => "Ask always",
            AutonomyLevel::SafeEdits => "Safe edits",
            AutonomyLevel::Supervised => "Supervised",
            AutonomyLevel::Autonomous => "Autonomous",
        }
    }

    /// Risk posture label displayed in the header badge.
    pub fn posture(self) -> &'static str {
        match self {
            AutonomyLevel::AskAlways => "Low risk",
            AutonomyLevel::SafeEdits => "Guarded",
            AutonomyLevel::Supervised => "Elevated",
            AutonomyLevel::Autonomous => "Full control",
        }
    }

    /// Semantic tone associated with this level.
    pub fn tone(self) -> Tone {
        match self {
            AutonomyLevel::AskAlways => Tone::Success,
            AutonomyLevel::SafeEdits => Tone::Accent,
            AutonomyLevel::Supervised => Tone::Warning,
            AutonomyLevel::Autonomous => Tone::Danger,
        }
    }

    /// Concise summary explaining what the agent may execute automatically.
    pub fn description(self) -> &'static str {
        match self {
            AutonomyLevel::AskAlways => {
                "Read files freely; request explicit approval before modifying code or running tools."
            }
            AutonomyLevel::SafeEdits => {
                "Apply scoped source edits automatically; confirm before executing terminal commands."
            }
            AutonomyLevel::Supervised => {
                "Edit files and run local verification tests; pause before pushing or deploying."
            }
            AutonomyLevel::Autonomous => {
                "Execute edits, tests, and branch workflows end-to-end inside the configured sandbox."
            }
        }
    }

    /// Returns whether a capability at `required_level` is granted automatically.
    pub fn grants(self, required_level: AutonomyLevel) -> bool {
        self >= required_level
    }
}

/// Interactive agent autonomy selector with gliding spring pill and live permission matrix.
pub struct AutonomyDial<S> {
    key: Key,
    level: AutonomyLevel,
    on_change: Option<Handler<S, AutonomyLevel>>,
}

impl<S: 'static> AutonomyDial<S> {
    /// Creates an autonomy dial initialized to `level`.
    pub fn new(key: impl Into<Key>, level: AutonomyLevel) -> AutonomyDial<S> {
        AutonomyDial {
            key: key.into(),
            level,
            on_change: None,
        }
    }

    /// Called when the user picks a new [`AutonomyLevel`].
    pub fn on_change(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, AutonomyLevel) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the autonomy dial element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let tone = self.level.tone();

        let header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(
                icon(Builtin::Shield)
                    .size(15.0)
                    .color(tone_color(t, tone))
                    .el(),
            )
            .child(
                text("Agent autonomy")
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(el().grow(1.0))
            .child(
                row()
                    .pad_xy(8.0, 2.0)
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, tone))
                    .animate(slip_spring())
                    .child(
                        text(self.level.posture())
                            .font_size(11.0)
                            .weight(t.text.weight.medium)
                            .color(tone_ink(t, tone)),
                    ),
            );

        let mut track = row()
            .key(format!("{k}-group"))
            .role(Role::RadioGroup)
            .label("Agent autonomy")
            .w_full()
            .pad(3.0)
            .gap(4.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line);

        for (idx, lvl) in AutonomyLevel::ALL.into_iter().enumerate() {
            let active = lvl == self.level;
            let on_ch = self.on_change.clone();
            let mut seg = row()
                .key(format!("{k}-lvl-{idx}"))
                .role(Role::Radio)
                .label(lvl.label())
                .checked(active)
                .grow(1.0)
                .min_w(0.0)
                .center()
                .pad_xy(8.0, 7.0)
                .radius(t.radii.small)
                .fill(if active { c.raised } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .border(
                    1.0,
                    if active {
                        control_border(t)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .animate(slip_spring())
                .child(
                    text(lvl.label())
                        .font_size(12.0)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(cb) = on_ch {
                seg = seg.on_press_with(move |s, a| cb(s, a, lvl));
            }
            track = track.child(pressable(t, seg, false));
        }

        {
            let choices: Vec<Choice> = AutonomyLevel::ALL
                .iter()
                .map(|lvl| Choice::new(lvl.label()))
                .collect();
            let from = (0..AutonomyLevel::ALL.len())
                .find(|i| cx.is_focused(&format!("{k}-lvl-{i}")))
                .unwrap_or(self.level as usize);
            let on_ch = self.on_change;
            let k_nav = k.clone();
            track = track.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                if let Some(ref cb) = on_ch {
                    cb(s, a, AutonomyLevel::ALL[to]);
                }
                a.focus(format!("{k_nav}-lvl-{to}"));
                true
            });
        }

        let capabilities = [
            ("Read workspace", AutonomyLevel::AskAlways),
            ("Edit source files", AutonomyLevel::SafeEdits),
            ("Run local tests", AutonomyLevel::Supervised),
            ("Push remote branch", AutonomyLevel::Autonomous),
        ];

        let mut matrix = wrap_row().w_full().gap(8.0);
        for (cap_label, req) in capabilities {
            let granted = self.level.grants(req);
            let cap_tone = if granted {
                Tone::Success
            } else {
                Tone::Neutral
            };
            matrix = matrix.child(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .pad_xy(10.0, 6.0)
                    .radius(t.radii.medium)
                    .fill(if granted {
                        tone_tint(t, Tone::Success)
                    } else {
                        c.sunken
                    })
                    .border(
                        1.0,
                        if granted {
                            tone_color(t, Tone::Success).with_alpha(0.35)
                        } else {
                            c.line
                        },
                    )
                    .animate(quick(t))
                    .child(
                        icon(if granted {
                            Builtin::CircleCheck
                        } else {
                            Builtin::CircleAlert
                        })
                        .size(13.0)
                        .color(if granted {
                            tone_ink(t, cap_tone)
                        } else {
                            c.text_muted
                        })
                        .el(),
                    )
                    .child(text(cap_label).font_size(11.5).color(if granted {
                        tone_ink(t, cap_tone)
                    } else {
                        c.text_muted
                    })),
            );
        }

        col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(header)
            .child(track)
            .child(
                text(self.level.description())
                    .font_size(12.0)
                    .color(c.text_body),
            )
            .child(matrix)
    }
}

// ---------------------------------------------------------------------------
// 4. AgentHandoffCard (Agent-to-Human / Specialist Escalation Card)
// ---------------------------------------------------------------------------

/// Resolution status of an [`AgentHandoffCard`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoffStatus {
    /// Waiting for reviewer decision.
    Pending,
    /// Accepted for execution by target specialist.
    Accepted,
    /// Redirected to another queue or specialist.
    Redirected,
    /// Human operator took over the session.
    TakenOver,
}

impl HandoffStatus {
    /// Human-readable status badge text.
    pub fn label(self) -> &'static str {
        match self {
            HandoffStatus::Pending => "Pending",
            HandoffStatus::Accepted => "Accepted",
            HandoffStatus::Redirected => "Redirected",
            HandoffStatus::TakenOver => "Takeover",
        }
    }

    /// Semantic tone for this handoff status.
    pub fn tone(self) -> Tone {
        match self {
            HandoffStatus::Pending => Tone::Warning,
            HandoffStatus::Accepted => Tone::Success,
            HandoffStatus::Redirected => Tone::Accent,
            HandoffStatus::TakenOver => Tone::Neutral,
        }
    }
}

/// Agent-to-human or specialist handoff escalation card with confidence badge and action bar.
pub struct AgentHandoffCard<S> {
    key: Key,
    from_agent: String,
    to_target: String,
    reason: String,
    excerpt: String,
    confidence_pct: u8,
    status: HandoffStatus,
    on_decision: Option<Handler<S, HandoffStatus>>,
}

impl<S: 'static> AgentHandoffCard<S> {
    /// Creates an agent handoff escalation card.
    pub fn new(
        key: impl Into<Key>,
        from_agent: impl Into<String>,
        to_target: impl Into<String>,
        reason: impl Into<String>,
        excerpt: impl Into<String>,
        confidence_pct: u8,
        status: HandoffStatus,
    ) -> AgentHandoffCard<S> {
        AgentHandoffCard {
            key: key.into(),
            from_agent: from_agent.into(),
            to_target: to_target.into(),
            reason: reason.into(),
            excerpt: excerpt.into(),
            confidence_pct: confidence_pct.min(100),
            status,
            on_decision: None,
        }
    }

    /// Called when the user selects Accept, Redirect, or Take over.
    pub fn on_decision(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, HandoffStatus) + 'static,
    ) -> Self {
        self.on_decision = Some(Rc::new(f));
        self
    }

    /// Builds the handoff escalation card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let st_tone = self.status.tone();

        let route_bar = wrap_row()
            .w_full()
            .align(Align::Center)
            .gap(6.0)
            .child(
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .pad_xy(8.0, 4.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(icon(Builtin::Bot).size(13.0).color(c.accent).el())
                    .child(
                        text(self.from_agent)
                            .font_size(11.5)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .wrap(false),
                    ),
            )
            .child(
                icon(Builtin::ArrowRight)
                    .size(12.0)
                    .color(c.text_muted)
                    .el(),
            )
            .child(
                row()
                    .align(Align::Center)
                    .gap(5.0)
                    .pad_xy(8.0, 4.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(icon(Builtin::Shield).size(13.0).color(c.text_body).el())
                    .child(
                        text(self.to_target)
                            .font_size(11.5)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .wrap(false),
                    ),
            )
            .child(el().grow(1.0))
            .child(
                row()
                    .shrink(0.0)
                    .pad_xy(8.0, 3.0)
                    .radius(t.radii.pill)
                    .fill(tone_tint(t, st_tone))
                    .animate(slip_spring())
                    .child(
                        text(self.status.label())
                            .font_size(11.0)
                            .weight(t.text.weight.medium)
                            .color(tone_ink(t, st_tone))
                            .wrap(false),
                    ),
            );

        let excerpt_box = col()
            .w_full()
            .pad_xy(12.0, 10.0)
            .gap(6.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        text(self.reason)
                            .font_size(12.0)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        text(format!("{}% confidence", self.confidence_pct))
                            .shrink(0.0)
                            .wrap(false)
                            .family(Family::Mono)
                            .font_size(11.0)
                            .color(c.text_muted),
                    ),
            )
            .child(text(self.excerpt).font_size(12.0).color(c.text_body));

        let make_btn = |suffix: &str, label: &str, primary: bool, target: HandoffStatus| {
            let active = self.status == target;
            let on_dec = self.on_decision.clone();
            let fill = if primary || active {
                c.accent
            } else {
                c.sunken
            };
            let fg = if primary || active {
                c.on_accent
            } else {
                c.text_strong
            };
            let mut b = row()
                .key(format!("{k}-{suffix}"))
                .role(Role::Button)
                .label(label)
                .align(Align::Center)
                .pad_xy(12.0, 7.0)
                .radius(t.radii.medium)
                .fill(fill)
                .hover_fill(if primary || active {
                    c.accent.mix(Color::WHITE, 0.08)
                } else {
                    hover_surface(t, c.sunken)
                })
                .border(
                    1.0,
                    if primary || active {
                        c.accent
                    } else {
                        control_border(t)
                    },
                )
                .animate(quick(t))
                .child(
                    text(label)
                        .font_size(12.0)
                        .weight(t.text.weight.medium)
                        .color(fg),
                );
            if let Some(cb) = on_dec {
                b = b.on_press_with(move |s, a| cb(s, a, target));
            }
            pressable(t, b, false)
        };

        let actions = wrap_row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(make_btn(
                "accept",
                "Accept handoff",
                self.status == HandoffStatus::Pending,
                HandoffStatus::Accepted,
            ))
            .child(make_btn(
                "redirect",
                "Redirect",
                false,
                HandoffStatus::Redirected,
            ))
            .child(make_btn(
                "takeover",
                "Take over",
                false,
                HandoffStatus::TakenOver,
            ));

        col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(route_bar)
            .child(excerpt_box)
            .child(actions)
    }
}

// ---------------------------------------------------------------------------
// 5. TestResultsPanel (Test Suite Runner + Expandable Stack-Trace Inspector)
// ---------------------------------------------------------------------------

/// Execution outcome of a single test case inside [`TestResultsPanel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestCaseStatus {
    /// Test passed.
    Passed,
    /// Test failed with an error message and stack frames.
    Failed,
    /// Test was skipped.
    Skipped,
}

impl TestCaseStatus {
    /// Display label for filter chips and badges.
    pub fn label(self) -> &'static str {
        match self {
            TestCaseStatus::Passed => "Passed",
            TestCaseStatus::Failed => "Failed",
            TestCaseStatus::Skipped => "Skipped",
        }
    }

    /// Semantic tone for this test status.
    pub fn tone(self) -> Tone {
        match self {
            TestCaseStatus::Passed => Tone::Success,
            TestCaseStatus::Failed => Tone::Danger,
            TestCaseStatus::Skipped => Tone::Warning,
        }
    }
}

/// One stack frame shown when a failing test row is expanded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackFrame {
    /// Function or symbol name.
    pub symbol: String,
    /// File path and line number (e.g. `"kit/src/ai_ops.rs:142"`).
    pub location: String,
}

impl StackFrame {
    /// Creates a stack-trace frame.
    pub fn new(symbol: impl Into<String>, location: impl Into<String>) -> StackFrame {
        StackFrame {
            symbol: symbol.into(),
            location: location.into(),
        }
    }
}

/// One test case entry in [`TestResultsPanel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCaseEntry {
    /// Stable identifier for expansion and key generation.
    pub id: String,
    /// Full test name (e.g. `"layout::flex_wrap_overflow"`).
    pub name: String,
    /// Execution status.
    pub status: TestCaseStatus,
    /// Duration in milliseconds.
    pub duration_ms: u32,
    /// Optional failure assertion message.
    pub message: Option<String>,
    /// Optional stack trace frames.
    pub frames: Vec<StackFrame>,
}

impl TestCaseEntry {
    /// Creates a passing or skipped test entry.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        status: TestCaseStatus,
        duration_ms: u32,
    ) -> TestCaseEntry {
        TestCaseEntry {
            id: id.into(),
            name: name.into(),
            status,
            duration_ms,
            message: None,
            frames: Vec::new(),
        }
    }

    /// Attaches a failure message and stack frames to this test entry.
    pub fn with_failure(
        mut self,
        message: impl Into<String>,
        frames: impl IntoIterator<Item = StackFrame>,
    ) -> Self {
        self.message = Some(message.into());
        self.frames = frames.into_iter().collect();
        self
    }
}

/// Filters test cases by optional [`TestCaseStatus`].
pub fn filter_test_cases(
    cases: &[TestCaseEntry],
    filter: Option<TestCaseStatus>,
) -> Vec<&TestCaseEntry> {
    cases
        .iter()
        .filter(|tc| filter.is_none_or(|st| tc.status == st))
        .collect()
}

/// Computes the pass rate percentage (`0.0..=100.0`) across `cases`.
pub fn test_pass_rate(cases: &[TestCaseEntry]) -> f32 {
    if cases.is_empty() {
        return 100.0;
    }
    let passed = cases
        .iter()
        .filter(|tc| tc.status == TestCaseStatus::Passed)
        .count();
    (passed as f32 / cases.len() as f32) * 100.0
}

/// Structured test suite results panel with status filters and expandable failure stack traces.
pub struct TestResultsPanel<S> {
    key: Key,
    suite_name: String,
    cases: Vec<TestCaseEntry>,
    filter: Option<TestCaseStatus>,
    expanded_id: Option<String>,
    on_filter: Option<Handler<S, Option<TestCaseStatus>>>,
    on_toggle: Option<Handler<S, String>>,
    on_rerun: Option<Action<S>>,
}

impl<S: 'static> TestResultsPanel<S> {
    /// Creates a test results panel.
    pub fn new(
        key: impl Into<Key>,
        suite_name: impl Into<String>,
        cases: impl IntoIterator<Item = TestCaseEntry>,
        filter: Option<TestCaseStatus>,
    ) -> TestResultsPanel<S> {
        TestResultsPanel {
            key: key.into(),
            suite_name: suite_name.into(),
            cases: cases.into_iter().collect(),
            filter,
            expanded_id: None,
            on_filter: None,
            on_toggle: None,
            on_rerun: None,
        }
    }

    /// Sets the currently expanded test case id (revealing its assertion message and stack trace).
    pub fn expanded(mut self, id: Option<String>) -> Self {
        self.expanded_id = id;
        self
    }

    /// Called when a status filter chip is pressed.
    pub fn on_filter(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, Option<TestCaseStatus>) + 'static,
    ) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Called when a test case row is pressed to toggle its stack trace.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called when the Rerun button is pressed.
    pub fn on_rerun(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_rerun = Some(Rc::new(f));
        self
    }

    /// Builds the test results panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let passed = self
            .cases
            .iter()
            .filter(|tc| tc.status == TestCaseStatus::Passed)
            .count();
        let failed = self
            .cases
            .iter()
            .filter(|tc| tc.status == TestCaseStatus::Failed)
            .count();
        let skipped = self
            .cases
            .iter()
            .filter(|tc| tc.status == TestCaseStatus::Skipped)
            .count();
        let pass_rate = test_pass_rate(&self.cases);

        let mut header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(icon(Builtin::FlaskConical).size(15.0).color(c.accent).el())
            .child(
                text(self.suite_name)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                text(format!("{pass_rate:.0}% passed"))
                    .family(Family::Mono)
                    .font_size(11.5)
                    .color(if failed > 0 {
                        tone_ink(t, Tone::Danger)
                    } else {
                        tone_ink(t, Tone::Success)
                    }),
            )
            .child(el().grow(1.0));

        if let Some(on_rerun) = self.on_rerun {
            let btn = pressable(
                t,
                row()
                    .key(format!("{k}-rerun"))
                    .role(Role::Button)
                    .label("Rerun suite")
                    .align(Align::Center)
                    .gap(5.0)
                    .pad_xy(10.0, 5.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .hover_fill(hover_surface(t, c.sunken))
                    .border(1.0, control_border(t))
                    .animate(quick(t))
                    .child(icon(Builtin::Play).size(11.0).color(c.text_body).el())
                    .child(
                        text("Rerun")
                            .font_size(11.5)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .on_press_with(move |s, a| on_rerun(s, a)),
                false,
            );
            header = header.child(btn);
        }

        let filter_specs: [(&str, String, Option<TestCaseStatus>); 4] = [
            ("all", format!("All ({})", self.cases.len()), None),
            (
                "passed",
                format!("Passed ({passed})"),
                Some(TestCaseStatus::Passed),
            ),
            (
                "failed",
                format!("Failed ({failed})"),
                Some(TestCaseStatus::Failed),
            ),
            (
                "skipped",
                format!("Skipped ({skipped})"),
                Some(TestCaseStatus::Skipped),
            ),
        ];

        let mut filters = wrap_row().w_full().gap(6.0);
        for (slug, lbl, st) in filter_specs {
            let active = self.filter == st;
            let on_flt = self.on_filter.clone();
            let mut chip = row()
                .key(format!("{k}-flt-{slug}"))
                .role(Role::Button)
                .label(lbl.clone())
                .pad_xy(10.0, 4.0)
                .radius(t.radii.pill)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
                .border(1.0, if active { control_border(t) } else { c.line })
                .animate(quick(t))
                .child(
                    text(lbl)
                        .font_size(11.5)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(cb) = on_flt {
                chip = chip.on_press_with(move |s, a| cb(s, a, st));
            }
            filters = filters.child(pressable(t, chip, false));
        }

        let visible = filter_test_cases(&self.cases, self.filter);
        let mut rows = col().w_full().gap(6.0);
        for tc in visible {
            let expanded = self.expanded_id.as_deref() == Some(tc.id.as_str());
            let has_detail = tc.message.is_some() || !tc.frames.is_empty();
            let tc_tone = tc.status.tone();
            let icon_kind = match tc.status {
                TestCaseStatus::Passed => Builtin::CircleCheck,
                TestCaseStatus::Failed => Builtin::Bug,
                TestCaseStatus::Skipped => Builtin::CircleAlert,
            };

            let mut head = row()
                .key(format!("{k}-row-{}", tc.id))
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .pad_xy(10.0, 8.0)
                .radius(t.radii.medium)
                .fill(if expanded {
                    hover_surface(t, c.sunken)
                } else {
                    c.sunken
                })
                .hover_fill(hover_surface(t, c.sunken))
                .border(1.0, if expanded { control_border(t) } else { c.line })
                .animate(quick(t))
                .child(
                    icon(icon_kind)
                        .size(13.0)
                        .color(tone_color(t, tc_tone))
                        .el(),
                )
                .child(
                    text(tc.name.clone())
                        .family(Family::Mono)
                        .font_size(12.0)
                        .color(c.text_strong)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(format!("{} ms", tc.duration_ms))
                        .family(Family::Mono)
                        .font_size(11.0)
                        .color(c.text_muted),
                );

            if has_detail {
                head = head.expanded(expanded);
                if expanded {
                    head = head.controls(format!("{k}-trace-{}", tc.id));
                }
                head = head.child(
                    icon(if expanded {
                        Builtin::ChevronUp
                    } else {
                        Builtin::ChevronDown
                    })
                    .size(12.0)
                    .color(c.text_muted)
                    .el(),
                );
            }

            if let Some(on_tog) = self.on_toggle.clone() {
                let id_c = tc.id.clone();
                head = pressable(
                    t,
                    head.role(Role::Button)
                        .label(format!("Inspect test {}", tc.name))
                        .on_press_with(move |s, a| on_tog(s, a, id_c.clone())),
                    false,
                );
            }

            let mut item = col().w_full().gap(4.0).child(head);
            if expanded && has_detail {
                if let Some(on_tog) = self.on_toggle.clone() {
                    let id_esc = tc.id.clone();
                    let row_key = format!("{k}-row-{}", tc.id);
                    item = item.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                        if ev.key == "Escape" && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
                            on_tog(s, a, id_esc.clone());
                            a.focus(row_key.clone());
                            return true;
                        }
                        false
                    });
                }
                let mut trace_box = col()
                    .key(format!("{k}-trace-{}", tc.id))
                    .w_full()
                    .pad_xy(12.0, 10.0)
                    .gap(6.0)
                    .radius(t.radii.medium)
                    .fill(tone_tint(t, Tone::Danger))
                    .border(1.0, tone_color(t, Tone::Danger).with_alpha(0.35))
                    .enter(reveal_slip(4.0))
                    .exit(collapse_exit(t));

                if let Some(msg) = &tc.message {
                    trace_box = trace_box.child(
                        text(msg.clone())
                            .family(Family::Mono)
                            .font_size(11.5)
                            .weight(t.text.weight.medium)
                            .color(tone_ink(t, Tone::Danger)),
                    );
                }
                for frame in &tc.frames {
                    trace_box = trace_box.child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(8.0)
                            .child(
                                text(format!("at {}", frame.symbol))
                                    .family(Family::Mono)
                                    .font_size(11.0)
                                    .color(c.text_strong)
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(
                                text(frame.location.clone())
                                    .family(Family::Mono)
                                    .font_size(11.0)
                                    .color(c.text_muted),
                            ),
                    );
                }
                item = item.child(trace_box);
            }
            rows = rows.child(item);
        }

        col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(10.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(header)
            .child(filters)
            .child(rows)
    }
}

// ---------------------------------------------------------------------------
// 6. InlineCitationCard (Numbered Inline Citations + Paginated Source Card)
// ---------------------------------------------------------------------------

/// One verifiable source referenced inside [`InlineCitationCard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitationSource {
    /// Document or article title.
    pub title: String,
    /// Host domain (e.g. `"docs.rs"`, `"w3.org"`).
    pub domain: String,
    /// Short supporting quote excerpt.
    pub excerpt: String,
    /// Publication year or revision label.
    pub published: String,
}

impl CitationSource {
    /// Creates a citation source entry.
    pub fn new(
        title: impl Into<String>,
        domain: impl Into<String>,
        excerpt: impl Into<String>,
        published: impl Into<String>,
    ) -> CitationSource {
        CitationSource {
            title: title.into(),
            domain: domain.into(),
            excerpt: excerpt.into(),
            published: published.into(),
        }
    }
}

/// Answer card with numbered inline citation chips and a paginated source preview card.
pub struct InlineCitationCard<S> {
    key: Key,
    claim: String,
    sources: Vec<CitationSource>,
    active_index: usize,
    on_select: Option<Handler<S, usize>>,
    on_open: Option<Handler<S, String>>,
}

impl<S: 'static> InlineCitationCard<S> {
    /// Creates an inline citation card with `active_index` displayed in the source preview.
    pub fn new(
        key: impl Into<Key>,
        claim: impl Into<String>,
        sources: impl IntoIterator<Item = CitationSource>,
        active_index: usize,
    ) -> InlineCitationCard<S> {
        InlineCitationCard {
            key: key.into(),
            claim: claim.into(),
            sources: sources.into_iter().collect(),
            active_index,
            on_select: None,
            on_open: None,
        }
    }

    /// Called when the user selects a citation chip or clicks prev/next pagination.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with the source title when the user clicks `Open source`.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the inline citation card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let total = self.sources.len();
        let active = if total == 0 {
            0
        } else {
            self.active_index.min(total - 1)
        };

        let mut chips = wrap_row().w_full().align(Align::Center).gap(6.0);
        for (idx, src) in self.sources.iter().enumerate() {
            let is_active = idx == active;
            let on_sel = self.on_select.clone();
            let mut chip = row()
                .key(format!("{k}-cite-{idx}"))
                .role(Role::Button)
                .label(format!("Citation {} {}", idx + 1, src.domain))
                .selected(is_active)
                .align(Align::Center)
                .gap(5.0)
                .pad_xy(8.0, 4.0)
                .radius(t.radii.pill)
                .fill(if is_active { c.accent } else { c.sunken })
                .hover_fill(if is_active {
                    c.accent.mix(Color::WHITE, 0.08)
                } else {
                    hover_surface(t, c.sunken)
                })
                .border(1.0, if is_active { c.accent } else { c.line })
                .animate(slip_spring())
                .child(
                    text(format!("[{}]", idx + 1))
                        .family(Family::Mono)
                        .font_size(11.0)
                        .weight(t.text.weight.semibold)
                        .color(if is_active { c.on_accent } else { c.accent }),
                )
                .child(
                    text(src.domain.clone())
                        .font_size(11.5)
                        .color(if is_active { c.on_accent } else { c.text_body }),
                );
            if let Some(cb) = on_sel {
                chip = chip.on_press_with(move |s, a| cb(s, a, idx));
            }
            chips = chips.child(pressable(t, chip, false));
        }

        if total > 0 {
            let choices: Vec<Choice> = self
                .sources
                .iter()
                .map(|src| Choice::new(src.domain.clone()))
                .collect();
            let from = (0..total)
                .find(|i| cx.is_focused(&format!("{k}-cite-{i}")))
                .unwrap_or(active);
            let on_sel = self.on_select.clone();
            let k_nav = k.clone();
            chips = chips.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Horizontal, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, Some(from), mv) else {
                    return false;
                };
                if let Some(ref cb) = on_sel {
                    cb(s, a, to);
                }
                a.focus(format!("{k_nav}-cite-{to}"));
                true
            });
        }

        let mut root = col()
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                text(self.claim)
                    .font_size(t.text.sm.size)
                    .color(c.text_strong),
            )
            .child(chips);

        if let Some(src) = self.sources.get(active) {
            let prev_idx = if active == 0 { total - 1 } else { active - 1 };
            let next_idx = (active + 1) % total;

            let nav_btn = |slug: &str, ic: Builtin, target_idx: usize, lbl: &str| {
                let on_sel = self.on_select.clone();
                let mut b = row()
                    .key(format!("{k}-{slug}"))
                    .role(Role::Button)
                    .label(lbl)
                    .size(26.0, 26.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(c.raised)
                    .hover_fill(hover_surface(t, c.raised))
                    .pressed_fill(held(t))
                    .border(1.0, c.line)
                    .animate(quick(t))
                    .child(icon(ic).size(12.0).color(c.text_body).el());
                if let Some(cb) = on_sel {
                    b = b.on_press_with(move |s, a| cb(s, a, target_idx));
                }
                pressable(t, b, total <= 1)
            };

            let mut footer = row()
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .child(
                    text(format!("{} / {}", active + 1, total))
                        .family(Family::Mono)
                        .font_size(11.0)
                        .color(c.text_muted),
                )
                .child(nav_btn(
                    "prev",
                    Builtin::ChevronLeft,
                    prev_idx,
                    "Previous source",
                ))
                .child(nav_btn(
                    "next",
                    Builtin::ChevronRight,
                    next_idx,
                    "Next source",
                ))
                .child(el().grow(1.0));

            if let Some(on_open) = self.on_open {
                let title_c = src.title.clone();
                let open_btn = pressable(
                    t,
                    row()
                        .key(format!("{k}-open"))
                        .role(Role::Button)
                        .label("Open source")
                        .align(Align::Center)
                        .gap(5.0)
                        .pad_xy(10.0, 5.0)
                        .radius(t.radii.medium)
                        .fill(c.raised)
                        .hover_fill(hover_surface(t, c.raised))
                        .border(1.0, control_border(t))
                        .animate(quick(t))
                        .child(icon(Builtin::BookOpen).size(12.0).color(c.accent).el())
                        .child(
                            text("Open source")
                                .font_size(11.5)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        )
                        .on_press_with(move |s, a| on_open(s, a, title_c.clone())),
                    false,
                );
                footer = footer.child(open_btn);
            }

            let preview = col()
                .key(format!("{k}-src-{active}"))
                .w_full()
                .pad_xy(12.0, 10.0)
                .gap(8.0)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line)
                .enter(reveal_slip(4.0))
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .child(icon(Builtin::Globe).size(13.0).color(c.accent).el())
                        .child(
                            text(src.title.clone())
                                .font_size(12.5)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(src.published.clone())
                                .font_size(11.0)
                                .color(c.text_muted),
                        ),
                )
                .child(text(src.excerpt.clone()).font_size(12.0).color(c.text_body))
                .child(footer);

            root = root.child(preview);
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_utilization_clamps_and_handles_zero_capacity() {
        assert_eq!(context_utilization_pct(100, 0), 0.0);
        assert!((context_utilization_pct(64_000, 128_000) - 50.0).abs() < 0.01);
        assert_eq!(context_utilization_pct(200_000, 128_000), 100.0);
    }

    #[test]
    fn fmt_tokens_formats_small_and_thousands() {
        assert_eq!(fmt_tokens(480), "480");
        assert_eq!(fmt_tokens(12_400), "12.4k");
    }

    #[test]
    fn checkpoint_delta_summary_handles_singular_and_plural() {
        let one = CheckpointEntry::new("c1", "r1", "Init", "2m ago", 1, 14, 2);
        let many = CheckpointEntry::new("c2", "r2", "Fix", "1m ago", 3, 42, 11);
        assert_eq!(checkpoint_delta_summary(&one), "1 file, +14 / -2");
        assert_eq!(checkpoint_delta_summary(&many), "3 files, +42 / -11");
    }

    #[test]
    fn autonomy_grants_monotonically() {
        assert!(AutonomyLevel::AskAlways.grants(AutonomyLevel::AskAlways));
        assert!(!AutonomyLevel::AskAlways.grants(AutonomyLevel::SafeEdits));
        assert!(AutonomyLevel::Supervised.grants(AutonomyLevel::SafeEdits));
        assert!(!AutonomyLevel::Supervised.grants(AutonomyLevel::Autonomous));
        assert!(AutonomyLevel::Autonomous.grants(AutonomyLevel::Autonomous));
    }

    #[test]
    fn test_case_filter_and_pass_rate() {
        let cases = vec![
            TestCaseEntry::new("t1", "a", TestCaseStatus::Passed, 12),
            TestCaseEntry::new("t2", "b", TestCaseStatus::Failed, 34),
            TestCaseEntry::new("t3", "c", TestCaseStatus::Passed, 8),
            TestCaseEntry::new("t4", "d", TestCaseStatus::Skipped, 0),
        ];
        assert_eq!(filter_test_cases(&cases, None).len(), 4);
        assert_eq!(
            filter_test_cases(&cases, Some(TestCaseStatus::Failed)).len(),
            1
        );
        assert!((test_pass_rate(&cases) - 50.0).abs() < 0.01);
    }
}
