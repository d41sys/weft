//! AI operations, evaluation, and citation components:
//! [`ContextMeter`], [`CheckpointBar`], [`AutonomyDial`], [`AgentHandoffCard`],
//! [`TestResultsPanel`], [`InlineCitationCard`], and [`SubagentRow`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Family, Key, KeyEvent, Role, col, el, icon, row,
    text, wrap_row,
};

use crate::agent_ui::SourceCitation;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{Card, CardStyle, card_frame};
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::divider::Divider;
use crate::look::{
    Action, Handler, Press, Pressing, Travel, control_border, disclosure_body, eased_height, held,
    hover, pressable, quick, reveal_slip, shimmer_text, switch_in, tone_color, tone_ink,
};
use crate::progress::{ProgressCircle, Spinner};
use crate::segment_track::{Segment, SegmentTrack};
use crate::tag::{Tag, TagSize};
use crate::telemetry::{CategoryBar, CategorySlice};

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
    compact: bool,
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
            compact: false,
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

    /// Draws the meter as one quiet line, for a composer or a status bar: a ring that fills
    /// as the window does, in the tone of how full it is, and the tokens used of the window.
    /// `model_name` names it for tools; the breakdown, the attachments and the compact
    /// button are not shown.
    pub fn compact(mut self, on: bool) -> Self {
        self.compact = on;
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

        if self.compact {
            let words = format!("{} / {}", fmt_tokens(total_used), fmt_tokens(self.capacity));
            return row()
                .key(self.key)
                .align(Align::Center)
                .gap(6.0)
                .shrink(0.0)
                .child(
                    ProgressCircle::new(format!("{k}:ring"), self.model_name)
                        .value(Some(f64::from(pct / 100.0)))
                        .size(14.0)
                        .stroke(2.0)
                        .tone(status_tone)
                        .build(cx),
                )
                .child(
                    text(words)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                );
        }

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
                Tag::new(format!("{pct:.0}% used"))
                    .tone(status_tone)
                    .build(cx),
            )
            .child(el().grow(1.0))
            .child(
                text(format!(
                    "{} / {} tokens",
                    fmt_tokens(total_used),
                    fmt_tokens(self.capacity)
                ))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
            );

        if let Some(on_compact) = self.on_compact {
            let btn = Button::new(format!("{k}-compact"), "Compact")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Compact)
                .icon(Builtin::Shrink)
                .on_press(move |s, a| on_compact(s, a))
                .build(cx)
                .label("Compact context");
            header = header.child(btn);
        }

        // Stacked breakdown track and legend delegated to CategoryBar
        let mut slices: Vec<CategorySlice> = self
            .segments
            .iter()
            .map(|seg| {
                let mut sl = CategorySlice::new(seg.label.clone(), f64::from(seg.tokens))
                    .detail(fmt_tokens(seg.tokens));
                if seg.tone == Tone::Neutral {
                    sl = sl.color(c.text_muted.with_alpha(0.55));
                } else {
                    sl = sl.tone(seg.tone);
                }
                sl
            })
            .collect();
        if att_sum > 0 {
            slices.push(
                CategorySlice::new("Attachments", f64::from(att_sum))
                    .color(c.accent.mix(c.success, 0.45))
                    .detail(fmt_tokens(att_sum)),
            );
        }
        let breakdown = CategoryBar::new(format!("{k}-bar"), "Context breakdown", slices)
            .height(10.0)
            .total(f64::from(self.capacity))
            .build(cx);

        let mut root = card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .child(header)
            .child(breakdown);

        if !self.attachments.is_empty() {
            let mut pills = wrap_row().w_full().gap(8.0).align(Align::Center);
            for att in self.attachments {
                let att_id = att.id.clone();
                let mut chip = Tag::new(att.name)
                    .size(TagSize::Medium)
                    .key(format!("{k}-att-{}", att.id))
                    .icon(Builtin::File)
                    .detail(fmt_tokens(att.tokens))
                    .press_to_remove(true);
                if let Some(rm) = self.on_remove.clone() {
                    chip = chip.on_remove(move |s, a| rm(s, a, att_id.clone()));
                }
                pills = pills.child(chip.build(cx));
            }
            root = root.child(Divider::horizontal().build(cx)).child(pills);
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

            let mut pill = Tag::new(cp.rev.clone())
                .key(format!("{k}-cp-{}", cp.id))
                .size(TagSize::Large)
                .icon(Builtin::GitFork)
                .detail(cp.timestamp.clone())
                .selected(is_active);
            if let Some(sel) = on_sel {
                pill = pill.on_press(move |s, a| sel(s, a, cp_id.clone()));
            }
            rail = rail.child(
                pill.build(cx)
                    .label(format!("Checkpoint {} {}", cp.rev, cp.summary))
                    .selected(is_active),
            );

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

        let mut root = card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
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
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(rail);

        if let Some(cp) = active {
            let cp_id = cp.id.clone();
            let mut detail = card_frame(t, CardStyle::Sunken, row())
                .key(format!("{k}-detail-{}", cp.id))
                .w_full()
                .align(Align::Center)
                .pad_xy(12.0, 10.0)
                .gap(12.0)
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
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                );

            if let Some(on_restore) = self.on_restore {
                let btn = Button::new(format!("{k}-restore"), format!("Restore {}", cp.rev))
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Small)
                    .icon(Builtin::RotateCcw)
                    .on_press(move |s, a| on_restore(s, a, cp_id.clone()))
                    .build(cx);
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
            .child(Tag::new(self.level.posture()).tone(tone).build(cx));

        let mut track = SegmentTrack::new(format!("{k}-group"), "Agent autonomy")
            .selected(Some(self.level as usize));
        for lvl in AutonomyLevel::ALL {
            track = track.segment(Segment::new(lvl.label()));
        }
        let mut track = track
            .build_with(cx, |idx, cell| {
                let lvl = AutonomyLevel::ALL[idx];
                let mut seg = cell
                    .key(format!("{k}-lvl-{idx}"))
                    .role(Role::Radio)
                    .label(lvl.label())
                    .checked(lvl == self.level)
                    .focusable();
                if let Some(cb) = self.on_change.clone() {
                    seg = seg.on_press_with(move |s, a| cb(s, a, lvl));
                }
                seg
            })
            .w_full();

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
            let mut chip = Tag::new(cap_label).size(TagSize::Large).icon(if granted {
                Builtin::CircleCheck
            } else {
                Builtin::CircleAlert
            });
            if granted {
                chip = chip.tone(Tone::Success);
            }
            matrix = matrix.child(chip.build(cx));
        }

        card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .child(header)
            .child(track)
            .child(
                text(self.level.description())
                    .font_size(t.text.sm.size)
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
/// The decisions show while the handoff is pending; once it is decided they give way to the
/// decision, which slips in where they were.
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

        let mut route_bar = wrap_row()
            .w_full()
            .align(Align::Center)
            .gap(6.0)
            .child(
                Tag::new(self.from_agent)
                    .size(TagSize::Medium)
                    .icon(Builtin::Bot)
                    .build(cx),
            )
            .child(
                icon(Builtin::ArrowRight)
                    .size(12.0)
                    .color(c.text_muted)
                    .el(),
            )
            .child(
                Tag::new(self.to_target)
                    .size(TagSize::Medium)
                    .icon(Builtin::Shield)
                    .build(cx),
            )
            .child(el().grow(1.0));
        // Pending, the state is a tag up here; decided, it is the line the decisions give way to.
        if self.status == HandoffStatus::Pending {
            route_bar = route_bar.child(Tag::new(self.status.label()).tone(st_tone).build(cx));
        }

        let excerpt_box = card_frame(t, CardStyle::Sunken, col())
            .w_full()
            .pad_xy(12.0, 10.0)
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        text(self.reason)
                            .font_size(t.text.sm.size)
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
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(
                text(self.excerpt)
                    .font_size(t.text.sm.size)
                    .color(c.text_body),
            );

        // The decision line (keyed by `switch_in` below) takes the focus from the button that
        // made it, which goes.
        let decision_key = format!("{k}:footer:1");
        let make_btn = |suffix: &str, label: &str, primary: bool, target: HandoffStatus| {
            let mut b = Button::new(format!("{k}-{suffix}"), label)
                .size(ButtonSize::Small)
                .variant(if primary {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                });
            if let Some(cb) = self.on_decision.clone() {
                let to = decision_key.clone();
                b = b.on_press(move |s, a| {
                    cb(s, a, target);
                    a.focus(to.as_str());
                });
            }
            b.build(cx)
        };

        let footer = if self.status == HandoffStatus::Pending {
            wrap_row()
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .child(make_btn(
                    "accept",
                    "Accept handoff",
                    true,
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
                ))
        } else {
            let hue = tone_color(t, st_tone);
            let glyph = match self.status {
                HandoffStatus::Accepted => Builtin::CircleCheck,
                HandoffStatus::Redirected => Builtin::ArrowRight,
                _ => Builtin::User,
            };
            row()
                .role(Role::Status)
                .label(self.status.label())
                .focusable()
                .w_full()
                .h(28.0)
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(icon(glyph).size(15.0).color(hue).el().a11y_hidden(true))
                .child(
                    text(self.status.label())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong)
                        .a11y_hidden(true),
                )
        };
        let decided = u8::from(self.status != HandoffStatus::Pending);

        card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
            .child(route_bar)
            .child(excerpt_box)
            .child(eased_height(
                col().key(format!("{k}:footer")).w_full().child(switch_in(
                    format!("{k}:footer:{decided}"),
                    Travel::between(Some(0), usize::from(decided)),
                    t,
                    footer,
                )),
            ))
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
                    .font_size(t.text.xs.size)
                    .color(if failed > 0 {
                        tone_ink(t, Tone::Danger)
                    } else {
                        tone_ink(t, Tone::Success)
                    }),
            )
            .child(el().grow(1.0));

        if let Some(on_rerun) = self.on_rerun {
            let btn = Button::new(format!("{k}-rerun"), "Rerun")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Compact)
                .icon(Builtin::Play)
                .on_press(move |s, a| on_rerun(s, a))
                .build(cx)
                .label("Rerun suite");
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
            let mut chip = Tag::new(lbl)
                .key(format!("{k}-flt-{slug}"))
                .size(TagSize::Medium)
                .selected(self.filter == st);
            if let Some(cb) = self.on_filter.clone() {
                chip = chip.on_press(move |s, a| cb(s, a, st));
            }
            filters = filters.child(chip.build(cx));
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

            let mut line = row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .pad_xy(10.0, t.spacing.s2)
                .child(
                    icon(icon_kind)
                        .size(13.0)
                        .color(tone_color(t, tc_tone))
                        .el(),
                )
                .child(
                    text(tc.name.clone())
                        .family(Family::Mono)
                        .font_size(t.text.sm.size)
                        .color(c.text_strong)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    row().w(56.0).shrink(0.0).justify(weft::Justify::End).child(
                        text(format!("{} ms", tc.duration_ms))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
                );
            line = if has_detail {
                line.child(crate::look::disclosure_chevron(
                    expanded,
                    12.0,
                    c.text_muted,
                ))
            } else {
                line.child(el().w(12.0).shrink(0.0))
            };

            let mut head = Card::new()
                .key(format!("{k}-row-{}", tc.id))
                .style(CardStyle::Sunken)
                .pad(0.0)
                .child(line);
            if has_detail {
                head = head.expanded(expanded);
            }
            if let Some(on_tog) = self.on_toggle.clone() {
                let id_c = tc.id.clone();
                head = head.on_press(format!("Inspect test {}", tc.name), move |s, a| {
                    on_tog(s, a, id_c.clone())
                });
            }
            let mut head = head.build(cx).w_full();
            if has_detail && expanded {
                head = head
                    .controls(format!("{k}-trace-{}:body", tc.id))
                    .border(1.0, control_border(t));
            }

            let mut trace_box = card_frame(t, CardStyle::Tone(Tone::Danger), col())
                .w_full()
                .pad_xy(12.0, 10.0)
                .gap(6.0);
            if expanded && has_detail {
                if let Some(msg) = &tc.message {
                    trace_box = trace_box.child(
                        text(msg.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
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
                                    .font_size(t.text.xs.size)
                                    .color(c.text_strong)
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(
                                text(frame.location.clone())
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted),
                            ),
                    );
                }
            }
            let mut item = col().w_full().gap(4.0).child(head);
            if expanded
                && has_detail
                && let Some(on_tog) = self.on_toggle.clone()
            {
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
            if has_detail {
                item = item.child(crate::look::disclosure_body(
                    format!("{k}-trace-{}", tc.id),
                    t,
                    expanded.then_some(trace_box),
                ));
            }
            rows = rows.child(item);
        }

        card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(10.0)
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
            let mut chip =
                SourceCitation::new(format!("{k}-cite-{idx}"), idx + 1, src.domain.clone())
                    .active(is_active);
            if let Some(cb) = self.on_select.clone() {
                chip = chip.on_press(move |s, a| cb(s, a, idx));
            }
            chips = chips.child(chip.build(cx).selected(is_active));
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

        let mut root = card_frame(t, CardStyle::Raised, col())
            .key(self.key)
            .w_full()
            .pad(t.spacing.s4)
            .gap(12.0)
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
                let mut b = IconButton::new(format!("{k}-{slug}"), lbl, ic)
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Compact)
                    .disabled(total <= 1);
                if let Some(cb) = self.on_select.clone() {
                    b = b.on_press(move |s, a| cb(s, a, target_idx));
                }
                b.build(cx)
            };

            let mut footer = row()
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .child(
                    text(format!("{} / {}", active + 1, total))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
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
                let open_btn = Button::new(format!("{k}-open"), "Open source")
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Compact)
                    .icon(Builtin::BookOpen)
                    .on_press(move |s, a| on_open(s, a, title_c.clone()))
                    .build(cx);
                footer = footer.child(open_btn);
            }

            let preview = card_frame(t, CardStyle::Sunken, col())
                .key(format!("{k}-src-{active}"))
                .w_full()
                .pad_xy(12.0, 10.0)
                .gap(8.0)
                .enter(reveal_slip(4.0))
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .child(icon(Builtin::Globe).size(13.0).color(c.accent).el())
                        .child(
                            text(src.title.clone())
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(src.published.clone())
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    text(src.excerpt.clone())
                        .font_size(t.text.sm.size)
                        .color(c.text_body),
                )
                .child(footer);

            root = root.child(preview);
        }

        root
    }
}

// ---------------------------------------------------------------------------
// 7. SubagentRow (Hierarchical subagent row with live status, depth rails, and child slot)
// ---------------------------------------------------------------------------

/// Lifecycle state of a delegated subagent inside [`SubagentRow`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubagentStatus {
    /// Queued and awaiting start.
    #[default]
    Pending,
    /// Actively executing.
    Running,
    /// Completed successfully.
    Done,
    /// Failed with an error.
    Failed,
    /// Cancelled before completion.
    Aborted,
    /// Alive and waiting for work.
    Idle,
    /// Suspended/paused while another branch runs.
    Parked,
}

impl SubagentStatus {
    /// Semantic [`Tone`] paired with this subagent status.
    pub fn tone(self) -> Tone {
        match self {
            SubagentStatus::Pending | SubagentStatus::Idle => Tone::Neutral,
            SubagentStatus::Running => Tone::Accent,
            SubagentStatus::Done => Tone::Success,
            SubagentStatus::Failed => Tone::Danger,
            SubagentStatus::Aborted | SubagentStatus::Parked => Tone::Warning,
        }
    }

    /// Vector icon paired with this subagent status.
    pub fn icon(self) -> Builtin {
        match self {
            SubagentStatus::Pending => Builtin::Clock,
            SubagentStatus::Running => Builtin::Bot,
            SubagentStatus::Done => Builtin::CircleCheck,
            SubagentStatus::Failed => Builtin::CircleAlert,
            SubagentStatus::Aborted => Builtin::CircleX,
            SubagentStatus::Idle => Builtin::Circle,
            SubagentStatus::Parked => Builtin::Pause,
        }
    }
}

/// Optional runtime counters shown on a [`SubagentRow`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubagentStats {
    /// Formatted elapsed duration (e.g. `"4.2s"`).
    pub elapsed: Option<String>,
    /// Tokens consumed by this subagent.
    pub tokens: Option<u32>,
    /// Number of tool calls made by this subagent.
    pub tool_calls: Option<u32>,
}

impl SubagentStats {
    /// Creates an empty stats bundle.
    pub fn new() -> SubagentStats {
        SubagentStats::default()
    }

    /// Sets formatted elapsed duration.
    pub fn elapsed(mut self, duration: impl Into<String>) -> Self {
        self.elapsed = Some(duration.into());
        self
    }

    /// Sets token count.
    pub fn tokens(mut self, tokens: u32) -> Self {
        self.tokens = Some(tokens);
        self
    }

    /// Sets tool-call count.
    pub fn tool_calls(mut self, calls: u32) -> Self {
        self.tool_calls = Some(calls);
        self
    }
}

/// Caller-supplied words for a [`SubagentRow`] (the kit carries no strings of its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubagentLabels {
    /// Word for [`SubagentStatus::Pending`].
    pub pending: String,
    /// Word for [`SubagentStatus::Running`].
    pub running: String,
    /// Word for [`SubagentStatus::Done`].
    pub done: String,
    /// Word for [`SubagentStatus::Failed`].
    pub failed: String,
    /// Word for [`SubagentStatus::Aborted`].
    pub aborted: String,
    /// Word for [`SubagentStatus::Idle`].
    pub idle: String,
    /// Word for [`SubagentStatus::Parked`].
    pub parked: String,
    /// Optional suffix appended after the tool-call count (e.g. `"tools"`).
    pub tools_suffix: String,
}

impl SubagentLabels {
    /// Returns the caller-supplied word for `status`.
    pub fn status(&self, status: SubagentStatus) -> &str {
        match status {
            SubagentStatus::Pending => &self.pending,
            SubagentStatus::Running => &self.running,
            SubagentStatus::Done => &self.done,
            SubagentStatus::Failed => &self.failed,
            SubagentStatus::Aborted => &self.aborted,
            SubagentStatus::Idle => &self.idle,
            SubagentStatus::Parked => &self.parked,
        }
    }
}

/// Nested subagent execution row with depth guide rails (`0..=6`), 7-state lifecycle indicator,
/// live thinking line, active tool badge, retry countdown, stats, and collapsible child slot.
///
/// Keys emitted:
/// - `<key>` — root wrapper
/// - `<key>:toggle` — header toggle button (when expandable or `on_toggle` is set)
/// - `<key>:body` — collapsible child slot wrapper
pub struct SubagentRow<S> {
    key: Key,
    name: String,
    role: Option<String>,
    status: SubagentStatus,
    labels: SubagentLabels,
    depth: u8,
    thinking: Option<String>,
    active_tool: Option<String>,
    retry_in: Option<String>,
    stats: SubagentStats,
    open: bool,
    child: Option<El<S>>,
    on_toggle: Option<Action<S>>,
}

impl<S: 'static> SubagentRow<S> {
    /// Creates a subagent row named `name` in `status` using caller-supplied `labels`.
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        status: SubagentStatus,
        labels: SubagentLabels,
    ) -> SubagentRow<S> {
        SubagentRow {
            key: key.into(),
            name: name.into(),
            role: None,
            status,
            labels,
            depth: 0,
            thinking: None,
            active_tool: None,
            retry_in: None,
            stats: SubagentStats::default(),
            open: false,
            child: None,
            on_toggle: None,
        }
    }

    /// Sets an optional role or model subtitle badge.
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// Sets the nesting depth (`0..=6`) rendered as vertical indentation guide rails.
    pub fn depth(mut self, depth: u8) -> Self {
        self.depth = depth.min(6);
        self
    }

    /// Sets a live thinking/activity line shown below the row header.
    pub fn thinking(mut self, line: impl Into<String>) -> Self {
        self.thinking = Some(line.into());
        self
    }

    /// Sets an active tool badge pill.
    pub fn active_tool(mut self, tool: impl Into<String>) -> Self {
        self.active_tool = Some(tool.into());
        self
    }

    /// Sets a retry countdown string (e.g. `"3s"`) shown as a warning badge.
    pub fn retry_in(mut self, countdown: impl Into<String>) -> Self {
        self.retry_in = Some(countdown.into());
        self
    }

    /// Sets optional runtime counters (elapsed time, tokens, tool calls).
    pub fn stats(mut self, stats: SubagentStats) -> Self {
        self.stats = stats;
        self
    }

    /// Sets whether the collapsible child slot is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Attaches a collapsible child element (for example nested subagent rows or tool calls).
    pub fn child(mut self, child: El<S>) -> Self {
        self.child = Some(child);
        self
    }

    /// Invoked when the row header is pressed to expand or collapse its child slot.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the subagent row element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let tone = self.status.tone();
        let status_word = self.labels.status(self.status);
        let expandable = self.child.is_some() || self.on_toggle.is_some();

        let status_mark = if self.status == SubagentStatus::Running {
            Spinner::new(format!("{k}:spin"), status_word)
                .size(14.0)
                .tone(Tone::Accent)
                .build(cx)
        } else {
            icon(self.status.icon())
                .size(14.0)
                .color(tone_color(t, tone))
                .el()
        };

        let mut head = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                el().size(16.0, 16.0)
                    .shrink(0.0)
                    .center()
                    .a11y_hidden(true)
                    .child(status_mark),
            )
            .child(
                text(self.name.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .max_lines(1),
            );

        if let Some(role) = &self.role {
            head = head.child(
                Tag::new(role.clone())
                    .tone(Tone::Neutral)
                    .size(TagSize::Small)
                    .build(cx),
            );
        }
        if let Some(tool) = &self.active_tool {
            head = head.child(
                Tag::new(tool.clone())
                    .icon(Builtin::Wrench)
                    .tone(Tone::Accent)
                    .size(TagSize::Small)
                    .build(cx),
            );
        }
        if let Some(retry) = &self.retry_in {
            head = head.child(
                Tag::new(retry.clone())
                    .icon(Builtin::Clock)
                    .tone(Tone::Warning)
                    .size(TagSize::Small)
                    .build(cx),
            );
        }

        head = head.child(el().grow(1.0));

        if let Some(calls) = self.stats.tool_calls {
            let calls_text = if self.labels.tools_suffix.is_empty() {
                calls.to_string()
            } else {
                format!("{calls} {}", self.labels.tools_suffix)
            };
            head = head.child(
                text(calls_text)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        if let Some(tokens) = self.stats.tokens {
            head = head.child(
                text(fmt_tokens(tokens))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        if let Some(elapsed) = &self.stats.elapsed {
            head = head.child(
                text(elapsed.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        if !status_word.is_empty() {
            head = head.child(
                Tag::new(status_word.to_string())
                    .tone(tone)
                    .size(TagSize::Small)
                    .build(cx),
            );
        }
        if expandable {
            head = head.child(
                icon(if self.open {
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

        let head_el = if expandable {
            let mut btn = head
                .key(format!("{k}:toggle"))
                .role(Role::Button)
                .label(self.name.clone())
                .value_text(status_word.to_string())
                .expanded(self.open)
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .radius(t.radii.medium)
                .fill(Color::TRANSPARENT)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .press(t, Press::Card)
                .animate(quick(t));
            if let Some(cb) = self.on_toggle {
                btn = btn.on_press_with(move |s, a| cb(s, a));
            }
            pressable(t, btn, false)
        } else {
            head.pad_xy(t.spacing.s3, t.spacing.s2)
        };

        let mut card = card_frame(t, CardStyle::Panel, col())
            .role(Role::Group)
            .label(self.name)
            .value_text(status_word.to_string())
            .grow(1.0)
            .min_w(0.0)
            .border(
                1.0,
                match self.status {
                    SubagentStatus::Running => c.accent.with_alpha(0.45),
                    SubagentStatus::Failed => c.danger.with_alpha(0.45),
                    _ => c.line,
                },
            )
            .child(head_el);

        if let Some(thought) = &self.thinking {
            let line = if self.status == SubagentStatus::Running {
                shimmer_text(
                    cx,
                    Key::from(format!("{k}:thinking")),
                    thought,
                    Family::Text,
                    t.text.xs.size,
                    t.text.weight.medium,
                    c.text_muted,
                )
            } else {
                text(thought.clone())
                    .key(format!("{k}:thinking"))
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .max_lines(2)
            };
            card = card.child(
                row()
                    .w_full()
                    .pad_edges(weft::Edges {
                        top: 0.0,
                        right: t.spacing.s3,
                        bottom: t.spacing.s2,
                        left: t.spacing.s3 + 24.0,
                    })
                    .child(line.grow(1.0).min_w(0.0)),
            );
        }

        let child_body = self.open.then_some(self.child).flatten().map(|inner| {
            col()
                .w_full()
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: t.spacing.s2,
                    bottom: t.spacing.s2,
                    left: t.spacing.s2,
                })
                .gap(t.spacing.s2)
                .child(Divider::horizontal().build(cx))
                .child(inner)
        });
        card = card.child(disclosure_body(format!("{k}:body"), t, child_body));

        let mut outer = row().key(self.key).w_full().align(Align::Stretch).gap(0.0);
        for _ in 0..self.depth {
            outer = outer.child(
                el().w(t.spacing.s4)
                    .shrink(0.0)
                    .align(Align::Center)
                    .a11y_hidden(true)
                    .child(el().w(1.5).h_full().fill(c.line)),
            );
        }
        outer.child(card)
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
