//! Signature kinetic, motion-first, and agent visualization components:
//! [`DynamicIsland`], [`AnimatedBeam`], [`AgentFleet`], [`CostWaterfall`],
//! [`GuardrailFunnel`], [`BorderBeamCard`], and [`InteractiveGrid`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Family, Key, Path, Point, Rect, Role, TextAlign,
    col, el, icon, path, row, text,
};

use crate::button::ButtonSize;
use crate::card::{Card, CardStyle, card_frame};
use crate::look::mark_in;
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Action, Handler, Press, Pressing, expand_spring, held, hover, hover_selected, ink_on_fill,
    pressable, quick, selected_fill, tone_color, tone_ink, tone_on_surface, tone_tint,
};
use crate::progress::ProgressBar;
use crate::segment_track::{Segment, SegmentTrack};
use crate::status_indicator::StatusIndicator;
use crate::tag::Tag;

// ---------------------------------------------------------------------------
// 1. DynamicIsland (Morphing 3-State Spring Pill)
// ---------------------------------------------------------------------------

/// Morphing expansion state of a [`DynamicIsland`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandState {
    /// Minimal ambient pill (`status dot + title + compact metric`).
    #[default]
    Compact,
    /// Medium live-activity strip with progress bar & quick toggle.
    Activity,
    /// Full interactive card with detail copy, progress, and action buttons.
    Expanded,
}

impl IslandState {
    /// Cycles to the next state (`Compact -> Activity -> Expanded -> Compact`).
    pub fn next(self) -> IslandState {
        match self {
            IslandState::Compact => IslandState::Activity,
            IslandState::Activity => IslandState::Expanded,
            IslandState::Expanded => IslandState::Compact,
        }
    }
}

/// Morphing Dynamic Island pill that transitions smoothly with
/// spring physics across [`IslandState::Compact`], [`IslandState::Activity`], and
/// [`IslandState::Expanded`].
pub struct DynamicIsland<S> {
    key: Key,
    state: IslandState,
    title: String,
    subtitle: String,
    metric: String,
    progress: f32,
    tone: Tone,
    on_state: Option<Handler<S, IslandState>>,
    on_action: Option<Action<S>>,
}

impl<S: 'static> DynamicIsland<S> {
    /// Creates a Dynamic Island in `state`.
    pub fn new(
        key: impl Into<Key>,
        state: IslandState,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        metric: impl Into<String>,
    ) -> DynamicIsland<S> {
        DynamicIsland {
            key: key.into(),
            state,
            title: title.into(),
            subtitle: subtitle.into(),
            metric: metric.into(),
            progress: 0.68,
            tone: Tone::Success,
            on_state: None,
            on_action: None,
        }
    }

    /// Sets live activity progress (`0.0..=1.0`).
    pub fn progress(mut self, ratio: f32) -> Self {
        self.progress = ratio.clamp(0.0, 1.0);
        self
    }

    /// Sets semantic status tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Called with the requested [`IslandState`].
    pub fn on_state(mut self, f: impl Fn(&mut S, &mut Act, IslandState) + 'static) -> Self {
        self.on_state = Some(Rc::new(f));
        self
    }

    /// Called when the expanded primary action button is pressed.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the Dynamic Island element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let dark = t.scheme.is_dark();
        let pill_bg = if dark {
            Color::rgba8(14, 14, 17, 255)
        } else {
            Color::rgba8(20, 20, 24, 255)
        };
        let pill_border = Color::rgba8(255, 255, 255, if dark { 28 } else { 36 });
        let fg = Color::WHITE;
        let fg_muted = Color::rgba8(255, 255, 255, 165);
        // The pill is dark in both schemes, so its tone comes from the pill, not the theme's
        // page: a near-black accent would vanish on it.
        let dot_col = tone_on_surface(t, self.tone, pill_bg);

        let (target_w, radius) = match self.state {
            IslandState::Compact => (214.0, 18.0),
            IslandState::Activity => (310.0, 20.0),
            IslandState::Expanded => (360.0, 22.0),
        };

        let mut header = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(
                StatusIndicator::tone(self.tone)
                    .color(dot_col)
                    .dot_only()
                    .build(cx),
            )
            .child(
                text(self.title.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(fg)
                    .grow(1.0),
            )
            .child(
                text(self.metric)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(dot_col),
            );

        if self.state != IslandState::Compact {
            let mut close_btn = row()
                .key(format!("{}:collapse", self.key))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label("Collapse island")
                .size(20.0, 20.0)
                .center()
                .radius(10.0)
                .fill(Color::WHITE.with_alpha(0.10))
                .hover_fill(Color::WHITE.with_alpha(0.18))
                .animate(quick(t))
                .child(icon(Builtin::Shrink).size(11.0).color(fg).into());
            if let Some(cb) = &self.on_state {
                let f = Rc::clone(cb);
                close_btn = close_btn.on_press_with(move |s, a| f(s, a, IslandState::Compact));
            }
            header = header.child(pressable(t, close_btn, false).focus_ring(Color::TRANSPARENT));
        }

        let mut island = col()
            .key(format!("{}:pill", self.key))
            .w(target_w)
            .pad_xy(
                14.0,
                if self.state == IslandState::Compact {
                    9.0
                } else {
                    12.0
                },
            )
            .gap(if self.state == IslandState::Compact {
                0.0
            } else {
                10.0
            })
            .fill(pill_bg)
            .border(1.0, pill_border)
            .radius(radius)
            .animate(expand_spring())
            .child(header);

        if self.state == IslandState::Activity || self.state == IslandState::Expanded {
            island = island.child(
                ProgressBar::new(format!("{}:progress", self.key), self.title.clone())
                    .value(Some(f64::from(self.progress)))
                    .tone(self.tone)
                    .colors(dot_col, dot_col.with_alpha(0.24))
                    .build(cx)
                    .w_full(),
            );
        }

        if self.state == IslandState::Expanded {
            // Hand-built: the island is a fixed dark pill in both schemes, so the
            // theme-ink Primary button would vanish against it in light mode.
            let mut act_btn = row()
                .key(format!("{}:act", self.key))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label("Inspect build")
                .h(26.0)
                .pad_xy(10.0, 0.0)
                .center()
                .radius(t.radii.pill)
                .fill(dot_col)
                .hover_fill(dot_col.mix(pill_bg, 0.14))
                .animate(quick(t))
                .child(
                    text("Inspect")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(ink_on_fill(dot_col)),
                );
            if let Some(cb) = self.on_action {
                act_btn = act_btn.on_press_with(move |s, a| cb(s, a));
            }
            island = island.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        text(self.subtitle)
                            .font_size(t.text.xs.size)
                            .color(fg_muted)
                            .grow(1.0),
                    )
                    .child(pressable(t, act_btn, false)),
            );
        }

        // Mode switcher beneath the island so users can morph directly between all 3 states
        let states = [
            (IslandState::Compact, "Compact"),
            (IslandState::Activity, "Activity"),
            (IslandState::Expanded, "Expanded"),
        ];
        let mut switcher = SegmentTrack::new(format!("{}:states", self.key), "Island state")
            .role(Role::TabList)
            .size(ButtonSize::XSmall)
            .equal(false)
            .selected(states.iter().position(|(st, _)| *st == self.state));
        for (_, lbl) in states {
            switcher = switcher.segment(Segment::new(lbl));
        }
        let switcher = switcher.build_with(cx, |i, cell| {
            let (st, lbl) = states[i];
            let mut cell = cell
                .key(format!("{}:st:{st:?}", self.key))
                .role(Role::Tab)
                .label(lbl)
                .selected(self.state == st)
                .focusable();
            if let Some(cb) = &self.on_state {
                let f = Rc::clone(cb);
                cell = cell.on_press_with(move |s, a| f(s, a, st));
            }
            cell
        });

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Dynamic Island")
            .w_full()
            .align(Align::Center)
            .gap(12.0)
            .child(island)
            .child(switcher)
    }
}

// ---------------------------------------------------------------------------
// 2. AnimatedBeam (GPU Curved Integration Beam Hub)
// ---------------------------------------------------------------------------

/// Samples a smooth horizontal S-curve (`from -> to`) into `steps + 1` points for GPU path
/// rendering and pulse orb positioning.
pub fn beam_curve_points(from: Point, to: Point, steps: usize) -> Vec<Point> {
    let steps = steps.max(4);
    let mid_x = (from.x + to.x) * 0.5;
    let c1 = Point::new(mid_x, from.y);
    let c2 = Point::new(mid_x, to.y);
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            let x = u * u * u * from.x
                + 3.0 * u * u * t * c1.x
                + 3.0 * u * t * t * c2.x
                + t * t * t * to.x;
            let y = u * u * u * from.y
                + 3.0 * u * u * t * c1.y
                + 3.0 * u * t * t * c2.y
                + t * t * t * to.y;
            Point::new(x, y)
        })
        .collect()
}

/// GPU vector curved integration beam diagram routing source nodes on the
/// left through curved Bézier tracks with luminous pulse orbs into a central hub and out to
/// destination nodes on the right.
pub struct AnimatedBeam {
    key: Key,
    hub_label: String,
    sources: Vec<(Builtin, String)>,
    targets: Vec<(Builtin, String)>,
    pulse_phase: f32,
}

impl AnimatedBeam {
    /// Creates a curved integration beam diagram.
    pub fn new(
        key: impl Into<Key>,
        hub_label: impl Into<String>,
        sources: impl IntoIterator<Item = (Builtin, impl Into<String>)>,
        targets: impl IntoIterator<Item = (Builtin, impl Into<String>)>,
    ) -> AnimatedBeam {
        AnimatedBeam {
            key: key.into(),
            hub_label: hub_label.into(),
            sources: sources.into_iter().map(|(g, s)| (g, s.into())).collect(),
            targets: targets.into_iter().map(|(g, s)| (g, s.into())).collect(),
            pulse_phase: 0.55,
        }
    }

    /// Sets the pulse position along each beam (`0.0..=1.0`).
    pub fn pulse_phase(mut self, phase: f32) -> Self {
        self.pulse_phase = phase.clamp(0.05, 0.95);
        self
    }

    /// Builds the animated beam hub element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let w = 420.0_f32;
        let h = 156.0_f32;
        let view = Rect::new(0.0, 0.0, w, h);

        let left_x = 46.0_f32;
        let mid_x = w * 0.5;
        let right_x = w - 46.0;
        let hub_pt = Point::new(mid_x, h * 0.5);

        let y_positions = |count: usize| -> Vec<f32> {
            let n = count.max(1);
            if n == 1 {
                vec![h * 0.5]
            } else {
                (0..n)
                    .map(|i| 28.0 + (i as f32 / (n - 1) as f32) * (h - 56.0))
                    .collect()
            }
        };

        let src_ys = y_positions(self.sources.len());
        let dst_ys = y_positions(self.targets.len());

        let mut base_tracks = Path::new();
        let mut active_pulses = Path::new();
        let mut orb_pts = Vec::new();

        let mut add_beam = |a: Point, b: Point, offset: f32| {
            let pts = beam_curve_points(a, b, 20);
            if let Some(&first) = pts.first() {
                base_tracks.move_to(first);
                for &pt in &pts[1..] {
                    base_tracks.line_to(pt);
                }
            }
            let p_idx = ((self.pulse_phase + offset).fract() * (pts.len() - 4) as f32) as usize;
            let end_idx = (p_idx + 4).min(pts.len() - 1);
            active_pulses.move_to(pts[p_idx]);
            for &pt in &pts[p_idx + 1..=end_idx] {
                active_pulses.line_to(pt);
            }
            orb_pts.push(pts[end_idx]);
        };

        for (i, &y) in src_ys.iter().enumerate() {
            add_beam(
                Point::new(left_x + 18.0, y),
                Point::new(hub_pt.x - 24.0, hub_pt.y),
                i as f32 * 0.17,
            );
        }
        for (i, &y) in dst_ys.iter().enumerate() {
            add_beam(
                Point::new(hub_pt.x + 24.0, hub_pt.y),
                Point::new(right_x - 18.0, y),
                i as f32 * 0.21 + 0.1,
            );
        }

        let mut stage = el()
            .size(w, h)
            .shrink(0.0)
            .child(
                path(base_tracks)
                    .view_box(view)
                    .path_stroke(c.line_strong.with_alpha(0.65), 1.5)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(active_pulses)
                    .view_box(view)
                    .path_stroke(c.accent, 2.4)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            );

        for pt in orb_pts {
            stage = stage.child(
                el().absolute()
                    .left(pt.x - 3.5)
                    .top(pt.y - 3.5)
                    .size(7.0, 7.0)
                    .radius(3.5)
                    .fill(c.accent),
            );
        }

        let node_tile = |x: f32, y: f32, glyph: Builtin, lbl: String| {
            card_frame(t, CardStyle::Panel, row())
                .absolute()
                .left(x - 18.0)
                .top(y - 18.0)
                .size(36.0, 36.0)
                .center()
                .label(lbl)
                .child(icon(glyph).size(15.0).color(c.text_strong).into())
        };

        for ((glyph, lbl), y) in self.sources.into_iter().zip(src_ys) {
            stage = stage.child(node_tile(left_x, y, glyph, lbl));
        }
        for ((glyph, lbl), y) in self.targets.into_iter().zip(dst_ys) {
            stage = stage.child(node_tile(right_x, y, glyph, lbl));
        }

        // Central hub
        stage = stage.child(
            col()
                .absolute()
                .left(hub_pt.x - 26.0)
                .top(hub_pt.y - 26.0)
                .size(52.0, 52.0)
                .center()
                .gap(2.0)
                .radius(t.radii.large)
                .fill(tone_tint(t, Tone::Accent))
                .border(1.5, c.accent)
                .child(
                    icon(Builtin::Zap)
                        .size(16.0)
                        .color(tone_ink(t, Tone::Accent))
                        .into(),
                )
                .child(
                    text(self.hub_label)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.bold)
                        .color(tone_ink(t, Tone::Accent)),
                ),
        );

        card_frame(t, CardStyle::Sunken, row())
            .key(self.key)
            .role(Role::Image)
            .label("Animated integration beam diagram")
            .w_full()
            .center()
            .pad_xy(t.spacing.s2, t.spacing.s1)
            .child(stage)
    }
}

// ---------------------------------------------------------------------------
// 3. AgentFleet (Multi-Agent Execution Monitor)
// ---------------------------------------------------------------------------

/// Execution state of one worker in an [`AgentFleet`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetStatus {
    /// Actively executing a turn.
    Running,
    /// Waiting on peer or user input.
    Waiting,
    /// Completed cleanly.
    Done,
}

impl FleetStatus {
    fn label(self) -> &'static str {
        match self {
            FleetStatus::Running => "Running",
            FleetStatus::Waiting => "Waiting",
            FleetStatus::Done => "Done",
        }
    }

    fn tone(self) -> Tone {
        match self {
            FleetStatus::Running => Tone::Accent,
            FleetStatus::Waiting => Tone::Warning,
            FleetStatus::Done => Tone::Success,
        }
    }
}

/// One parallel agent entry in an [`AgentFleet`].
#[derive(Clone, Debug, PartialEq)]
pub struct FleetAgent {
    /// Unique worker id.
    pub id: String,
    /// Role display name (e.g. `"Codebase Researcher"`).
    pub role: String,
    /// Current action summary.
    pub task: String,
    /// Live status.
    pub status: FleetStatus,
    /// Completion ratio (`0.0..=1.0`).
    pub progress: f32,
    /// Token count string (e.g. `"14.2k tok"`).
    pub tokens: String,
}

impl FleetAgent {
    /// Creates an agent fleet worker row.
    pub fn new(
        id: impl Into<String>,
        role: impl Into<String>,
        task: impl Into<String>,
        status: FleetStatus,
        progress: f32,
        tokens: impl Into<String>,
    ) -> FleetAgent {
        FleetAgent {
            id: id.into(),
            role: role.into(),
            task: task.into(),
            status,
            progress: progress.clamp(0.0, 1.0),
            tokens: tokens.into(),
        }
    }
}

/// Live multi-agent fleet dashboard displaying parallel agent workers,
/// semantic state pills, progress tracks, right-aligned token columns, and click focus.
pub struct AgentFleet<S> {
    key: Key,
    agents: Vec<FleetAgent>,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> AgentFleet<S> {
    /// Creates an agent fleet monitor.
    pub fn new(
        key: impl Into<Key>,
        agents: impl IntoIterator<Item = FleetAgent>,
        selected: Option<String>,
    ) -> AgentFleet<S> {
        AgentFleet {
            key: key.into(),
            agents: agents.into_iter().collect(),
            selected,
            on_select: None,
        }
    }

    /// Called when an agent row is selected.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the agent fleet element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let running = self
            .agents
            .iter()
            .filter(|a| a.status == FleetStatus::Running)
            .count();

        let mut list = col().w_full().pad(t.spacing.s1).gap(3.0);
        for ag in self.agents {
            let active = self.selected.as_deref() == Some(ag.id.as_str());
            let tone = ag.status.tone();
            let mut item = col()
                .key(format!("{}:ag:{}", self.key, ag.id))
                .role(Role::ListItem)
                .label(ag.role.clone())
                .selected(active)
                .w_full()
                .pad_xy(t.spacing.s2, 7.0)
                .gap(5.0)
                .radius(t.radii.small)
                .fill(if active {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(
                            text(ag.role)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .grow(1.0),
                        )
                        .child(Tag::new(ag.status.label()).tone(tone).build(cx))
                        .child(
                            text(ag.tokens)
                                .w(64.0)
                                .shrink(0.0)
                                .text_align(TextAlign::End)
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(10.0)
                        .child(
                            text(ag.task)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted)
                                .grow(1.0),
                        )
                        .child(
                            ProgressBar::new(
                                format!("{}:ag:{}:progress", self.key, ag.id),
                                format!("{} progress", ag.status.label()),
                            )
                            .value(Some(f64::from(ag.progress)))
                            .tone(tone)
                            .build(cx)
                            .w(72.0)
                            .shrink(0.0),
                        ),
                );
            if let Some(cb) = &self.on_select {
                let f = Rc::clone(cb);
                let id = ag.id;
                item = item.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            list = list.child(pressable(t, item, false).focus_ring(Color::TRANSPARENT));
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label("Agent fleet")
            .w_full()
            .clip()
            .child(
                row()
                    .w_full()
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(icon(Builtin::Bot).size(14.0).color(c.accent).into())
                    .child(
                        text("Active Agent Fleet")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("{running} running"))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(Divider::horizontal().build(cx))
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 4. CostWaterfall (LLM Execution Cost & Token Breakdown)
// ---------------------------------------------------------------------------

/// One cost segment in a [`CostWaterfall`].
#[derive(Clone, Debug, PartialEq)]
pub struct CostStage {
    /// Stage label (e.g. `"Prompt"`, `"Reasoning"`, `"Tool I/O"`).
    pub label: String,
    /// Cost in USD.
    pub cost_usd: f64,
    /// Semantic tone.
    pub tone: Tone,
}

impl CostStage {
    /// Creates a cost waterfall stage.
    pub fn new(label: impl Into<String>, cost_usd: f64, tone: Tone) -> CostStage {
        CostStage {
            label: label.into(),
            cost_usd: cost_usd.max(0.0),
            tone,
        }
    }
}

/// Computes total USD cost across stages.
pub fn total_cost_usd(stages: &[CostStage]) -> f64 {
    stages.iter().map(|s| s.cost_usd).sum()
}

/// LLM / agent execution cost waterfall showing cumulative proportional bars,
/// exact USD figures, and right-aligned percentage shares.
pub struct CostWaterfall {
    key: Key,
    stages: Vec<CostStage>,
}

impl CostWaterfall {
    /// Creates a cost waterfall chart from ordered `stages`.
    pub fn new(key: impl Into<Key>, stages: impl IntoIterator<Item = CostStage>) -> CostWaterfall {
        CostWaterfall {
            key: key.into(),
            stages: stages.into_iter().collect(),
        }
    }

    /// Builds the cost waterfall element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let total = total_cost_usd(&self.stages).max(1e-9);
        let mut cum = 0.0_f64;

        let mut rows = col().w_full().gap(8.0);
        for st in &self.stages {
            let start_frac = (cum / total).clamp(0.0, 1.0) as f32;
            let width_frac =
                (st.cost_usd / total).clamp(0.02, (1.0 - start_frac as f64).max(0.02)) as f32;
            let trail_frac = (1.0 - start_frac - width_frac).max(0.0001);
            let pct = (st.cost_usd / total * 100.0).round() as u32;
            cum += st.cost_usd;

            let colr = tone_color(t, st.tone);
            rows = rows.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        text(st.label.clone())
                            .w(74.0)
                            .shrink(0.0)
                            .font_size(t.text.xs.size)
                            .color(c.text_body),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .h(14.0)
                            .radius(t.radii.small)
                            .fill(c.sunken)
                            .clip()
                            .child(el().w(0.0).grow(start_frac.max(0.0001)))
                            .child(el().w(0.0).grow(width_frac).h_full().radius(3.0).fill(colr))
                            .child(el().w(0.0).grow(trail_frac)),
                    )
                    .child(
                        text(format!("${:.4}", st.cost_usd))
                            .w(56.0)
                            .shrink(0.0)
                            .text_align(TextAlign::End)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_strong),
                    )
                    .child(
                        text(format!("{pct}%"))
                            .w(32.0)
                            .shrink(0.0)
                            .text_align(TextAlign::End)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Image)
            .label("Cost waterfall")
            .w_full()
            .pad(t.spacing.s3)
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text("Run Cost Breakdown")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("Total ${total:.4}"))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.accent),
                    ),
            )
            .child(rows)
    }
}

// ---------------------------------------------------------------------------
// 5. GuardrailFunnel (AI Safety & Policy Evaluation Gates)
// ---------------------------------------------------------------------------

/// One policy gate inside a [`GuardrailFunnel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardrailGate {
    /// Policy gate name (e.g. `"PII Redaction"`, `"Tool Sandbox"`).
    pub name: String,
    /// Items passed cleanly.
    pub passed: u32,
    /// Items intercepted / blocked.
    pub blocked: u32,
}

impl GuardrailGate {
    /// Creates a guardrail policy gate.
    pub fn new(name: impl Into<String>, passed: u32, blocked: u32) -> GuardrailGate {
        GuardrailGate {
            name: name.into(),
            passed,
            blocked,
        }
    }
}

/// AI safety & evaluation guardrail pipeline: the policy gates in order, each with a bar of
/// what reached it (against what entered the first gate) and aligned passed and blocked counts.
pub struct GuardrailFunnel {
    key: Key,
    label: String,
    headings: Option<(String, String)>,
    gates: Vec<GuardrailGate>,
}

impl GuardrailFunnel {
    /// Creates a guardrail pipeline named `label` from ordered `gates`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        gates: impl IntoIterator<Item = GuardrailGate>,
    ) -> GuardrailFunnel {
        GuardrailFunnel {
            key: key.into(),
            label: label.into(),
            headings: None,
            gates: gates.into_iter().collect(),
        }
    }

    /// Names the passed and blocked columns in a header row above the gates.
    pub fn headings(mut self, passed: impl Into<String>, blocked: impl Into<String>) -> Self {
        self.headings = Some((passed.into(), blocked.into()));
        self
    }

    /// Builds the guardrail pipeline element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let entered = self
            .gates
            .first()
            .map_or(1, |g| g.passed.saturating_add(g.blocked))
            .max(1) as f32;
        let (index_w, num_w, flow_w) = (22.0, 56.0, 120.0);
        let number = |n: u32, color: Color, weight| {
            text(n.to_string())
                .w(num_w)
                .shrink(0.0)
                .text_align(TextAlign::End)
                .family(Family::Mono)
                .font_size(t.text.sm.size)
                .weight(weight)
                .color(color)
                .wrap(false)
        };

        let mut list = col().w_full();
        if let Some((passed, blocked)) = &self.headings {
            let heading = |words: &str| {
                text(words.to_owned())
                    .w(num_w)
                    .shrink(0.0)
                    .text_align(TextAlign::End)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .wrap(false)
            };
            list = list.child(
                row()
                    .w_full()
                    .a11y_hidden(true)
                    .pad_xy(0.0, 6.0)
                    .gap(t.spacing.s3)
                    .child(el().grow(1.0))
                    .child(heading(passed))
                    .child(heading(blocked)),
            );
        }
        for (i, g) in self.gates.into_iter().enumerate() {
            let clean = g.blocked == 0;
            let share = (g.passed as f32 / entered).clamp(0.0, 1.0);
            let lost = (g.blocked as f32 / entered).clamp(0.0, 1.0 - share);
            let name = match &self.headings {
                Some((passed, blocked)) => {
                    format!("{}: {} {passed}, {} {blocked}", g.name, g.passed, g.blocked)
                }
                None => format!("{}: {} / {}", g.name, g.passed, g.blocked),
            };
            // What passed this gate, then what it blocked, against what entered the first.
            let flow = row()
                .w(flow_w)
                .shrink(0.0)
                .h(6.0)
                .radius(t.radii.pill)
                .fill(c.sunken)
                .clip()
                .child(
                    el().w(0.0)
                        .grow(share)
                        .h_full()
                        .fill(tone_color(t, Tone::Success))
                        .enter(mark_in(t, i, -10.0, 0.0)),
                )
                .child(
                    el().w(0.0)
                        .grow(lost)
                        .h_full()
                        .fill(tone_color(t, Tone::Danger)),
                )
                .child(el().w(0.0).grow((1.0 - share - lost).max(0.0001)));
            list = list.child(el().w_full().h(1.0).fill(c.line)).child(
                row()
                    .key(format!("{k}:gate:{i}"))
                    .role(Role::ListItem)
                    .label(name)
                    .w_full()
                    .pad_xy(0.0, 10.0)
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(
                        text(format!("{:02}", i + 1))
                            .w(index_w)
                            .shrink(0.0)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        icon(Builtin::Shield)
                            .size(14.0)
                            .color(if clean { c.success } else { c.warning })
                            .into(),
                    )
                    .child(
                        text(g.name)
                            .w(0.0)
                            .grow(1.0)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .wrap(false),
                    )
                    .child(flow)
                    .child(number(g.passed, c.text_strong, t.text.weight.semibold))
                    .child(number(
                        g.blocked,
                        if clean {
                            c.text_muted
                        } else {
                            tone_ink(t, Tone::Danger)
                        },
                        if clean {
                            t.text.weight.regular
                        } else {
                            t.text.weight.semibold
                        },
                    )),
            );
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::List)
            .label(self.label)
            .w_full()
            .pad_xy(t.spacing.s4, t.spacing.s2)
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 6. BorderBeamCard (Spotlight Card)
// ---------------------------------------------------------------------------

/// High-craft spotlight card with luminous top accent beam, icon tile, KPI value,
/// and tactile spring hover/press response.
pub struct BorderBeamCard<S> {
    key: Key,
    eyebrow: String,
    title: String,
    body: String,
    metric: String,
    glyph: Builtin,
    tone: Tone,
    on_press: Option<Action<S>>,
}

impl<S: 'static> BorderBeamCard<S> {
    /// Creates a luminous spotlight border-beam card.
    pub fn new(
        key: impl Into<Key>,
        eyebrow: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
        metric: impl Into<String>,
        glyph: Builtin,
        tone: Tone,
    ) -> BorderBeamCard<S> {
        BorderBeamCard {
            key: key.into(),
            eyebrow: eyebrow.into(),
            title: title.into(),
            body: body.into(),
            metric: metric.into(),
            glyph,
            tone,
            on_press: None,
        }
    }

    /// Called when the spotlight card is clicked.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the border-beam spotlight card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let colr = tone_color(t, self.tone);

        let mut card = Card::new()
            .key(self.key)
            .pad(0.0)
            // Luminous top beam highlight strip
            .child(
                row()
                    .w_full()
                    .h(2.5)
                    .child(el().w(0.0).grow(0.3).h_full().fill(colr.with_alpha(0.15)))
                    .child(el().w(0.0).grow(1.4).h_full().fill(colr))
                    .child(el().w(0.0).grow(0.3).h_full().fill(colr.with_alpha(0.15))),
            )
            .child(
                col()
                    .w_full()
                    .pad(t.spacing.s4)
                    .gap(t.spacing.s2)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .child(
                                row()
                                    .size(28.0, 28.0)
                                    .shrink(0.0)
                                    .center()
                                    .radius(t.radii.small)
                                    .fill(tone_tint(t, self.tone))
                                    .child(
                                        icon(self.glyph)
                                            .size(14.0)
                                            .color(tone_ink(t, self.tone))
                                            .into(),
                                    ),
                            )
                            .child(
                                text(self.eyebrow)
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(tone_ink(t, self.tone))
                                    .grow(1.0),
                            )
                            .child(
                                text(self.metric)
                                    .family(Family::Mono)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.bold)
                                    .color(c.text_strong),
                            ),
                    )
                    .child(
                        text(self.title.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.body)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );
        if let Some(cb) = self.on_press {
            card = card.on_press(self.title.clone(), move |s, a| cb(s, a));
        }
        card.build(cx)
            .gap(0.0)
            .clip()
            .border(1.0, colr.with_alpha(0.38))
            .hover_border(colr)
    }
}

// ---------------------------------------------------------------------------
// 7. InteractiveGrid (Interactive Tile Matrix)
// ---------------------------------------------------------------------------

/// Computes Manhattan distance between two cells in a grid of `cols` columns.
pub fn grid_distance(a: usize, b: usize, cols: usize) -> usize {
    let cols = cols.max(1);
    let (ar, ac) = (a / cols, a % cols);
    let (br, bc) = (b / cols, b % cols);
    ar.abs_diff(br) + ac.abs_diff(bc)
}

/// Interactive ripple tile matrix
/// where hovering or clicking any cell radiates a distance-attenuated accent glow to neighbors.
pub struct InteractiveGrid<S> {
    key: Key,
    rows: usize,
    cols: usize,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    on_click: Option<Handler<S, usize>>,
}

impl<S: 'static> InteractiveGrid<S> {
    /// Creates an interactive `rows x cols` tile matrix.
    pub fn new(
        key: impl Into<Key>,
        rows: usize,
        cols: usize,
        active: Option<usize>,
    ) -> InteractiveGrid<S> {
        InteractiveGrid {
            key: key.into(),
            rows: rows.clamp(2, 8),
            cols: cols.clamp(4, 16),
            active,
            on_hover: None,
            on_click: None,
        }
    }

    /// Called when hovering over a cell index (or `None` on leave).
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Called when clicking a cell index.
    pub fn on_click(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    /// Builds the interactive grid element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        let mut matrix = col().w_full().gap(4.0);
        for r in 0..self.rows {
            let mut line = row().w_full().gap(4.0);
            for col_i in 0..self.cols {
                let idx = r * self.cols + col_i;
                let dist = self.active.map(|a| grid_distance(a, idx, self.cols));
                let (bg, brd) = match dist {
                    Some(0) => (c.accent, c.accent),
                    Some(1) => (c.accent.with_alpha(0.32), c.accent.with_alpha(0.55)),
                    Some(2) => (c.accent.with_alpha(0.14), c.line_strong),
                    _ => (c.sunken, c.line),
                };

                let mut cell = el()
                    .key(format!("{}:g:{idx}", self.key))
                    .grow(1.0)
                    .h(22.0)
                    .radius(t.radii.small)
                    .fill(bg)
                    .hover_fill(c.accent.with_alpha(0.45))
                    .border(1.0, brd)
                    .animate(quick(t));
                if let Some(cb) = &self.on_hover {
                    let f = Rc::clone(cb);
                    cell = cell.on_hover_with(move |s, a, over| {
                        if over {
                            f(s, a, Some(idx));
                        }
                    });
                }
                if let Some(cb) = &self.on_click {
                    let f = Rc::clone(cb);
                    cell = cell.on_press_with(move |s, a| f(s, a, idx));
                }
                line = line.child(cell);
            }
            matrix = matrix.child(line);
        }

        let mut wrap = card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label("Interactive grid matrix")
            .w_full()
            .pad(t.spacing.s3)
            .child(matrix);
        if let Some(cb) = self.on_hover {
            wrap = wrap.on_hover_with(move |s, a, over| {
                if !over {
                    cb(s, a, None);
                }
            });
        }
        wrap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_state_cycles_through_all_three_modes() {
        assert_eq!(IslandState::Compact.next(), IslandState::Activity);
        assert_eq!(IslandState::Activity.next(), IslandState::Expanded);
        assert_eq!(IslandState::Expanded.next(), IslandState::Compact);
    }

    #[test]
    fn beam_curve_points_match_exact_endpoints() {
        let a = Point::new(10.0, 20.0);
        let b = Point::new(200.0, 90.0);
        let pts = beam_curve_points(a, b, 12);
        assert_eq!(pts.len(), 13);
        assert_eq!(pts[0], a);
        assert_eq!(pts[12], b);
    }

    #[test]
    fn cost_waterfall_and_grid_distance_compute_accurately() {
        let stages = [
            CostStage::new("Prompt", 0.0040, Tone::Accent),
            CostStage::new("Reasoning", 0.0110, Tone::Success),
        ];
        assert!((total_cost_usd(&stages) - 0.0150).abs() < 1e-6);
        assert_eq!(grid_distance(0, 11, 10), 2);
    }
}
