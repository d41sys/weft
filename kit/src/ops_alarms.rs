//! ISA-18.2 operational alarm telemetry and two-click inline destructive confirmation:
//! [`AlarmPriority`], [`AlarmState`], [`Alarm`], [`AlarmCounts`], [`AlarmFilter`],
//! [`AlarmMark`], [`Annunciator`], [`AlarmList`], and [`ConfirmButton`].
//!
//! Every component settles strictly to `0 Hz` idle CPU (no unconditional `cx.phase` loops) and
//! encodes alarm priority and state with color-independent geometric GPU vector marks
//! ([`AlarmMark`]) alongside text labels so operators never rely on color alone (WCAG 1.4.1).

use std::f32::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, Color, ColorExt, Cx, El, Family, Join, Justify, Key, KeyEvent, Path,
    Point, Rect, Role, Theme, col, el, icon, path, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Action, Handler, held, held_surface, hover, hover_surface, pressable, quick, tone_color,
    tone_ink, tone_tint,
};

/// Sanitizes an `f32`, replacing `NaN` or infinite values with `fallback`.
#[inline]
fn finite_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

/// Picks a high-contrast ink (`#09090B` or `#FFFFFF`) over a solid fill color, using the WCAG
/// 4.5:1 luminance crossover (`0.183`) so solid pills and buttons always exceed `4.5:1` contrast.
#[inline]
fn contrast_ink(bg: Color) -> Color {
    if bg.luminance() > 0.183 {
        Color::hex(0x09090B)
    } else {
        Color::WHITE
    }
}

/// ISA-18.2 alarm priority level, ordered from most severe ([`AlarmPriority::Emergency`]) to
/// advisory ([`AlarmPriority::Low`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlarmPriority {
    /// Immediate life-safety, hardware-damage, or critical stall condition (highest priority).
    Emergency,
    /// Significant process deviation requiring rapid operator intervention.
    High,
    /// Abnormal operating condition requiring timely attention.
    Medium,
    /// Diagnostic or advisory condition (lowest priority).
    Low,
}

impl AlarmPriority {
    /// Every priority level in descending severity order.
    pub const ALL: [AlarmPriority; 4] = [
        AlarmPriority::Emergency,
        AlarmPriority::High,
        AlarmPriority::Medium,
        AlarmPriority::Low,
    ];

    /// Human-readable display label for this priority.
    pub fn label(self) -> &'static str {
        match self {
            AlarmPriority::Emergency => "Emergency",
            AlarmPriority::High => "High",
            AlarmPriority::Medium => "Medium",
            AlarmPriority::Low => "Low",
        }
    }

    /// Compact uppercase priority code.
    pub fn short_label(self) -> &'static str {
        match self {
            AlarmPriority::Emergency => "EMG",
            AlarmPriority::High => "HIGH",
            AlarmPriority::Medium => "MED",
            AlarmPriority::Low => "LOW",
        }
    }

    /// Semantic [`Tone`] associated with this priority.
    pub fn tone(self) -> Tone {
        match self {
            AlarmPriority::Emergency => Tone::Danger,
            AlarmPriority::High => Tone::Warning,
            AlarmPriority::Medium => Tone::Accent,
            AlarmPriority::Low => Tone::Neutral,
        }
    }

    /// Numeric severity rank (`0` = Emergency .. `3` = Low).
    #[inline]
    pub fn rank(self) -> u8 {
        match self {
            AlarmPriority::Emergency => 0,
            AlarmPriority::High => 1,
            AlarmPriority::Medium => 2,
            AlarmPriority::Low => 3,
        }
    }
}

/// ISA-18.2 alarm lifecycle state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlarmState {
    /// Abnormal condition active and awaiting operator acknowledgement (`UNACK`).
    ActiveUnack,
    /// Abnormal condition active and acknowledged by an operator (`ACK`).
    ActiveAck,
    /// Condition returned to normal, still awaiting operator acknowledgement (`RTN`).
    ClearedUnseen,
    /// Point within normal operating limits and acknowledged (`OK`).
    Normal,
}

impl AlarmState {
    /// Every alarm state in operational attention order.
    pub const ALL: [AlarmState; 4] = [
        AlarmState::ActiveUnack,
        AlarmState::ClearedUnseen,
        AlarmState::ActiveAck,
        AlarmState::Normal,
    ];

    /// Compact ISA-18.2 state badge text (`"UNACK"`, `"ACK"`, `"RTN"`, `"OK"`).
    pub fn badge_label(self) -> &'static str {
        match self {
            AlarmState::ActiveUnack => "UNACK",
            AlarmState::ActiveAck => "ACK",
            AlarmState::ClearedUnseen => "RTN",
            AlarmState::Normal => "OK",
        }
    }

    /// Plain-language state description for assistive technologies.
    pub fn description(self) -> &'static str {
        match self {
            AlarmState::ActiveUnack => "Active unacknowledged",
            AlarmState::ActiveAck => "Active acknowledged",
            AlarmState::ClearedUnseen => "Returned to normal, unacknowledged",
            AlarmState::Normal => "Normal",
        }
    }

    /// Returns `true` when the underlying process condition is currently abnormal.
    #[inline]
    pub fn is_active(self) -> bool {
        matches!(self, AlarmState::ActiveUnack | AlarmState::ActiveAck)
    }

    /// Sort rank placing unacknowledged conditions ahead of acknowledged and normal points.
    #[inline]
    fn sort_rank(self) -> u8 {
        match self {
            AlarmState::ActiveUnack => 0,
            AlarmState::ClearedUnseen => 1,
            AlarmState::ActiveAck => 2,
            AlarmState::Normal => 3,
        }
    }
}

/// One monitored telemetry point in an ISA-18.2 [`Annunciator`] or [`AlarmList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alarm {
    /// Stable unique identifier used for keys and acknowledgement callbacks.
    pub id: String,
    /// Instrument or telemetry tag code (e.g. `"GPU-01"`).
    pub tag: String,
    /// Short alarm description (e.g. `"Metal command queue stall"`).
    pub label: String,
    /// Subsystem or plant area (e.g. `"Renderer"`).
    pub area: String,
    /// Current formatted measurement reading (e.g. `"18.4 ms"`).
    pub value: String,
    /// Last transition timestamp string (e.g. `"21:42:08"`).
    pub timestamp: String,
    /// ISA-18.2 alarm priority level.
    pub priority: AlarmPriority,
    /// Current ISA-18.2 acknowledgement & activity state.
    pub state: AlarmState,
}

impl Alarm {
    /// Creates an [`Alarm`] with required identifiers, priority, and state.
    pub fn new(
        id: impl Into<String>,
        tag: impl Into<String>,
        label: impl Into<String>,
        priority: AlarmPriority,
        state: AlarmState,
    ) -> Alarm {
        Alarm {
            id: id.into(),
            tag: tag.into(),
            label: label.into(),
            area: String::new(),
            value: String::new(),
            timestamp: String::new(),
            priority,
            state,
        }
    }

    /// Sets the subsystem or plant area name.
    pub fn area(mut self, area: impl Into<String>) -> Self {
        self.area = area.into();
        self
    }

    /// Sets the current formatted live value reading.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// Sets the formatted transition timestamp.
    pub fn timestamp(mut self, timestamp: impl Into<String>) -> Self {
        self.timestamp = timestamp.into();
        self
    }
}

/// Summary counts computed by [`count_alarms`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AlarmCounts {
    /// Total number of monitored points.
    pub total: usize,
    /// Points awaiting operator acknowledgement (`ActiveUnack` + `ClearedUnseen`).
    pub unacknowledged: usize,
    /// Points currently in an abnormal active condition (`ActiveUnack` + `ActiveAck`).
    pub active: usize,
    /// Points that returned to normal but have not yet been acknowledged (`ClearedUnseen`).
    pub cleared_unseen: usize,
    /// Points in steady normal state (`Normal`).
    pub normal: usize,
}

/// Filter selection for [`AlarmList`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AlarmFilter {
    /// Show every monitored point.
    #[default]
    All,
    /// Show only points awaiting operator acknowledgement (`ActiveUnack` and `ClearedUnseen`).
    Waiting,
    /// Show points matching a specific [`AlarmPriority`].
    Priority(AlarmPriority),
}

impl AlarmFilter {
    /// All six filter pills in toolbar display order.
    pub const ALL: [AlarmFilter; 6] = [
        AlarmFilter::All,
        AlarmFilter::Waiting,
        AlarmFilter::Priority(AlarmPriority::Emergency),
        AlarmFilter::Priority(AlarmPriority::High),
        AlarmFilter::Priority(AlarmPriority::Medium),
        AlarmFilter::Priority(AlarmPriority::Low),
    ];

    /// Display label for the filter pill.
    pub fn label(self) -> &'static str {
        match self {
            AlarmFilter::All => "All",
            AlarmFilter::Waiting => "Waiting",
            AlarmFilter::Priority(p) => p.label(),
        }
    }

    /// Stable key suffix for the filter pill.
    pub fn id(self) -> &'static str {
        match self {
            AlarmFilter::All => "all",
            AlarmFilter::Waiting => "waiting",
            AlarmFilter::Priority(AlarmPriority::Emergency) => "emergency",
            AlarmFilter::Priority(AlarmPriority::High) => "high",
            AlarmFilter::Priority(AlarmPriority::Medium) => "medium",
            AlarmFilter::Priority(AlarmPriority::Low) => "low",
        }
    }

    /// Returns `true` when `alarm` matches this filter.
    pub fn matches(self, alarm: &Alarm) -> bool {
        match self {
            AlarmFilter::All => true,
            AlarmFilter::Waiting => needs_acknowledge(alarm.state),
            AlarmFilter::Priority(p) => alarm.priority == p,
        }
    }
}

/// Returns `true` if an alarm in `state` is waiting for operator acknowledgement
/// (`ActiveUnack` or `ClearedUnseen`).
#[inline]
pub fn needs_acknowledge(state: AlarmState) -> bool {
    matches!(state, AlarmState::ActiveUnack | AlarmState::ClearedUnseen)
}

/// Applies an ISA-18.2 operator acknowledgement transition:
/// - `ActiveUnack` → `ActiveAck`
/// - `ClearedUnseen` → `Normal`
/// - `ActiveAck` and `Normal` remain unchanged.
#[inline]
pub fn acknowledge_alarm(state: AlarmState) -> AlarmState {
    match state {
        AlarmState::ActiveUnack => AlarmState::ActiveAck,
        AlarmState::ClearedUnseen => AlarmState::Normal,
        other => other,
    }
}

/// Tallies total, unacknowledged, active, cleared-unseen, and normal counts for `alarms`.
pub fn count_alarms(alarms: &[Alarm]) -> AlarmCounts {
    let mut counts = AlarmCounts {
        total: alarms.len(),
        ..AlarmCounts::default()
    };
    for alarm in alarms {
        if needs_acknowledge(alarm.state) {
            counts.unacknowledged += 1;
        }
        if alarm.state.is_active() {
            counts.active += 1;
        }
        match alarm.state {
            AlarmState::ClearedUnseen => counts.cleared_unseen += 1,
            AlarmState::Normal => counts.normal += 1,
            AlarmState::ActiveUnack | AlarmState::ActiveAck => {}
        }
    }
    counts
}

/// Returns indices into `alarms` ordered by ISA-18.2 operator urgency:
/// `ActiveUnack` first, then `ClearedUnseen`, then `ActiveAck`, then `Normal`, breaking ties by
/// priority (`Emergency` → `High` → `Medium` → `Low`) and preserving original order for equal keys.
pub fn sort_alarms(alarms: &[Alarm]) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..alarms.len()).collect();
    indices.sort_by_key(|&i| {
        let a = &alarms[i];
        (a.state.sort_rank(), a.priority.rank(), i)
    });
    indices
}

/// Returns sorted indices into `alarms` that satisfy `filter`.
pub fn filter_alarms(alarms: &[Alarm], filter: AlarmFilter) -> Vec<usize> {
    sort_alarms(alarms)
        .into_iter()
        .filter(|&i| filter.matches(&alarms[i]))
        .collect()
}

// ---------------------------------------------------------------------------
// Theme-derived ISA-18.2 palette helpers
// ---------------------------------------------------------------------------

/// High-contrast semantic stroke/fill color for an [`AlarmPriority`].
fn priority_color(t: &Theme, priority: AlarmPriority) -> Color {
    let c = &t.colors;
    match priority {
        AlarmPriority::Emergency => c.danger,
        AlarmPriority::High => c.warning,
        AlarmPriority::Medium => t.code.function,
        AlarmPriority::Low => c.text_muted,
    }
}

/// High-contrast text ink (`>= 4.5:1`) for an [`AlarmPriority`] on raised or softly tinted surfaces.
fn priority_ink(t: &Theme, priority: AlarmPriority) -> Color {
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    match priority {
        AlarmPriority::Emergency => c.danger.mix(c.text_strong, if dark { 0.14 } else { 0.24 }),
        AlarmPriority::High => c.warning.mix(c.text_strong, if dark { 0.14 } else { 0.44 }),
        AlarmPriority::Medium => t
            .code
            .function
            .mix(c.text_strong, if dark { 0.12 } else { 0.18 }),
        AlarmPriority::Low => c.text_body,
    }
}

/// Crisp state badge pill (`UNACK` / `ACK` / `RTN` / `OK`) rendered with >= 4.5:1 contrast.
fn state_pill<S>(cx: &Cx, priority: AlarmPriority, state: AlarmState) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    let pri = priority_color(t, priority);
    let pri_text = priority_ink(t, priority);

    let (bg, border, ink) = match state {
        AlarmState::ActiveUnack => {
            let fill = match (priority, dark) {
                (AlarmPriority::Low, _) => c.text_strong,
                (AlarmPriority::Emergency, true) => pri.mix(Color::BLACK, 0.32),
                (AlarmPriority::High, false) => pri.mix(Color::BLACK, 0.24),
                _ => pri,
            };
            (fill, fill, contrast_ink(fill))
        }
        AlarmState::ClearedUnseen => (
            c.raised.mix(pri, if dark { 0.22 } else { 0.12 }),
            pri.with_alpha(if dark { 0.72 } else { 0.58 }),
            pri_text,
        ),
        AlarmState::ActiveAck => (
            c.sunken.mix(pri, if dark { 0.16 } else { 0.08 }),
            pri.with_alpha(if dark { 0.45 } else { 0.36 }),
            pri_text,
        ),
        AlarmState::Normal => (
            c.sunken.mix(c.success, if dark { 0.14 } else { 0.09 }),
            c.success.with_alpha(if dark { 0.40 } else { 0.34 }),
            tone_ink(t, Tone::Success),
        ),
    };

    row()
        .shrink(0.0)
        .h(20.0)
        .pad_xy(6.0, 0.0)
        .radius(t.radii.small)
        .fill(bg)
        .border(1.0, border)
        .align(Align::Center)
        .justify(Justify::Center)
        .child(
            text(state.badge_label())
                .font_size(t.text.xs.size)
                .family(Family::Mono)
                .weight(t.text.weight.semibold)
                .color(ink)
                .wrap(false),
        )
}

// ---------------------------------------------------------------------------
// 1. AlarmMark (color-independent GPU weft::Path priority & state glyph)
// ---------------------------------------------------------------------------

/// Constructs the closed geometric polygon for `priority` centered at `(12.0, 12.0)` on a `24×24`
/// viewBox with outer radius `r`.
fn alarm_shape_path(priority: AlarmPriority, r: f32) -> Path {
    let cx = 12.0;
    let cy = 12.0;
    let mut p = Path::new();
    match priority {
        AlarmPriority::Emergency => {
            // 8-point star-octagon (double-diamond) — unmistakable from triangle/diamond/square.
            let inner = r * 0.68;
            for i in 0..16 {
                let rad = if i % 2 == 0 { r } else { inner };
                let angle = -FRAC_PI_2 + (i as f32) * (PI / 8.0);
                let pt = Point::new(cx + rad * angle.cos(), cy + rad * angle.sin());
                if i == 0 {
                    p.move_to(pt);
                } else {
                    p.line_to(pt);
                }
            }
            p.close();
        }
        AlarmPriority::High => {
            // Upward warning triangle with balanced optical centroid.
            let top_y = cy - r * 0.96;
            let bot_y = cy + r * 0.80;
            let half_w = r * 0.98;
            p.move_to(Point::new(cx, top_y));
            p.line_to(Point::new(cx + half_w, bot_y));
            p.line_to(Point::new(cx - half_w, bot_y));
            p.close();
        }
        AlarmPriority::Medium => {
            // Crisp 4-point diamond.
            p.move_to(Point::new(cx, cy - r));
            p.line_to(Point::new(cx + r, cy));
            p.line_to(Point::new(cx, cy + r));
            p.line_to(Point::new(cx - r, cy));
            p.close();
        }
        AlarmPriority::Low => {
            // Balanced square.
            let s = r * 0.78;
            p.move_to(Point::new(cx - s, cy - s));
            p.line_to(Point::new(cx + s, cy - s));
            p.line_to(Point::new(cx + s, cy + s));
            p.line_to(Point::new(cx - s, cy + s));
            p.close();
        }
    }
    p
}

/// Color-independent geometric GPU vector mark encoding both [`AlarmPriority`] (by shape:
/// double-diamond star-octagon, upward triangle, diamond, square) and [`AlarmState`] (solid core
/// with attention halo for `ActiveUnack`, solid fill for `ActiveAck`, hollow outline with center
/// dot for `ClearedUnseen`, quiet hollow outline for `Normal`).
pub struct AlarmMark {
    priority: AlarmPriority,
    state: AlarmState,
    size: f32,
    key: Option<Key>,
}

impl AlarmMark {
    /// Creates an [`AlarmMark`] for `priority` and `state`.
    pub fn new(priority: AlarmPriority, state: AlarmState) -> AlarmMark {
        AlarmMark {
            priority,
            state,
            size: 18.0,
            key: None,
        }
    }

    /// Sets the rendered square size in logical pixels (default `18.0`, clamped `12.0..=64.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = finite_f32(px, 18.0).clamp(12.0, 64.0);
        self
    }

    /// Sets an element key for this mark.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the vector mark element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let pri_col = priority_color(t, self.priority);
        let vb = Rect::new(0.0, 0.0, 24.0, 24.0);
        let s = self.size;

        let mut frame = el()
            .role(Role::Image)
            .label(format!(
                "{} priority, {}",
                self.priority.label(),
                self.state.description()
            ))
            .size(s, s)
            .shrink(0.0);

        if let Some(k) = self.key {
            frame = frame.key(k);
        }

        match self.state {
            AlarmState::ActiveUnack => {
                // Solid core + distinct outer attention ring so ActiveUnack stands out without animation.
                let outer = alarm_shape_path(self.priority, 10.6);
                let core = alarm_shape_path(self.priority, 6.7);
                frame
                    .child(
                        path(outer)
                            .view_box(vb)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(s, s)
                            .path_stroke(pri_col, 1.4)
                            .stroke_cap(Cap::Round)
                            .stroke_join(Join::Round)
                            .a11y_hidden(true),
                    )
                    .child(
                        path(core)
                            .view_box(vb)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(s, s)
                            .path_fill(pri_col)
                            .a11y_hidden(true),
                    )
            }
            AlarmState::ActiveAck => {
                // Solid filled polygon without outer attention ring.
                let solid = alarm_shape_path(self.priority, 8.6);
                frame.child(
                    path(solid)
                        .view_box(vb)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(s, s)
                        .path_fill(pri_col)
                        .a11y_hidden(true),
                )
            }
            AlarmState::ClearedUnseen => {
                // Hollow outlined polygon + center dot indicating RTN awaiting ack.
                let outline = alarm_shape_path(self.priority, 8.8);
                let mut dot = Path::new();
                let cy = if self.priority == AlarmPriority::High {
                    13.2
                } else {
                    12.0
                };
                dot.arc(Point::new(12.0, cy), 2.2, 2.2, 0.0, std::f32::consts::TAU);
                frame
                    .child(
                        path(outline)
                            .view_box(vb)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(s, s)
                            .path_stroke(pri_col, 1.85)
                            .stroke_cap(Cap::Round)
                            .stroke_join(Join::Round)
                            .a11y_hidden(true),
                    )
                    .child(
                        path(dot)
                            .view_box(vb)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(s, s)
                            .path_fill(pri_col)
                            .a11y_hidden(true),
                    )
            }
            AlarmState::Normal => {
                // Quiet hollow outline in muted neutral stroke.
                let outline = alarm_shape_path(self.priority, 8.2);
                frame.child(
                    path(outline)
                        .view_box(vb)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(s, s)
                        .path_stroke(c.text_muted, 1.55)
                        .stroke_cap(Cap::Round)
                        .stroke_join(Join::Round)
                        .a11y_hidden(true),
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Annunciator (ISA-18.2 fixed-order tiled alarm board)
// ---------------------------------------------------------------------------

/// ISA-18.2 tiled alarm annunciator panel displaying every monitored point in fixed panel order.
///
/// Waiting tiles ([`AlarmState::ActiveUnack`] and [`AlarmState::ClearedUnseen`]) carry crisp
/// tonal borders, distinct hover/pressed surfaces, and keyboard-focusable button interaction that
/// invokes [`Annunciator::on_acknowledge`] with the tile's alarm `id`.
pub struct Annunciator<S> {
    key: Key,
    label: String,
    alarms: Vec<Alarm>,
    columns: usize,
    on_acknowledge: Option<Handler<S, String>>,
}

impl<S: 'static> Annunciator<S> {
    /// Creates an annunciator panel displaying `alarms` in their given fixed order.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        alarms: impl IntoIterator<Item = Alarm>,
    ) -> Annunciator<S> {
        Annunciator {
            key: key.into(),
            label: label.into(),
            alarms: alarms.into_iter().collect(),
            columns: 4,
            on_acknowledge: None,
        }
    }

    /// Sets the number of columns in the fixed grid (default `4`, clamped `1..=8`).
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.clamp(1, 8);
        self
    }

    /// Called with the alarm `id` when an operator presses a waiting tile.
    pub fn on_acknowledge(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_acknowledge = Some(Rc::new(f));
        self
    }

    /// Builds the annunciator grid element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let k = self.key.as_str().to_owned();
        let counts = count_alarms(&self.alarms);

        // Panel header bar
        let mut header_right = row().align(Align::Center).gap(8.0);
        if counts.unacknowledged > 0 {
            let waiting_bg = c.raised.mix(c.danger, if dark { 0.22 } else { 0.10 });
            header_right = header_right.child(
                row()
                    .h(22.0)
                    .pad_xy(8.0, 0.0)
                    .radius(t.radii.pill)
                    .fill(waiting_bg)
                    .border(1.0, c.danger.with_alpha(if dark { 0.55 } else { 0.42 }))
                    .align(Align::Center)
                    .gap(5.0)
                    .child(
                        icon(Builtin::CircleAlert)
                            .size(12.0)
                            .color(priority_ink(t, AlarmPriority::Emergency))
                            .el(),
                    )
                    .child(
                        text(format!("{} waiting", counts.unacknowledged))
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(priority_ink(t, AlarmPriority::Emergency))
                            .wrap(false),
                    ),
            );
        }
        header_right = header_right.child(
            text(format!(
                "{} active · {} points",
                counts.active, counts.total
            ))
            .font_size(t.text.xs.size)
            .color(c.text_muted)
            .wrap(false),
        );

        let header = row()
            .w_full()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(8.0)
            .child(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(icon(Builtin::Blocks).size(14.0).color(c.text_muted).el())
                    .child(
                        text(self.label.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    ),
            )
            .child(header_right);

        let mut grid = col().w_full().gap(8.0);
        if self.alarms.is_empty() {
            grid = grid.child(
                row()
                    .w_full()
                    .pad_xy(12.0, 18.0)
                    .radius(t.radii.medium)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .justify(Justify::Center)
                    .child(
                        text("No monitored points configured.")
                            .font_size(t.text.sm.size)
                            .color(c.text_muted),
                    ),
            );
        } else {
            for chunk in self.alarms.chunks(self.columns) {
                let mut r = row().w_full().gap(8.0);
                for alarm in chunk {
                    let tile = build_annunciator_tile(cx, &k, alarm, self.on_acknowledge.as_ref());
                    r = r.child(tile);
                }
                for _ in chunk.len()..self.columns {
                    r = r.child(el().w(0.0).grow(1.0).a11y_hidden(true));
                }
                grid = grid.child(r);
            }
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label(self.label)
                .w_full()
                .pad(12.0)
                .gap(10.0)
                .child(header)
                .child(grid),
        )
    }
}

/// Builds a single fixed-order tile inside [`Annunciator`].
fn build_annunciator_tile<S: 'static>(
    cx: &Cx,
    parent_key: &str,
    alarm: &Alarm,
    on_acknowledge: Option<&Handler<S, String>>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    let pri = priority_color(t, alarm.priority);
    let pri_text = priority_ink(t, alarm.priority);
    let waiting = needs_acknowledge(alarm.state);

    let (base_bg, border_w, border_col, hover_border_col) = match alarm.state {
        AlarmState::ActiveUnack => (
            c.raised.mix(pri, if dark { 0.16 } else { 0.08 }),
            1.5,
            pri.with_alpha(if dark { 0.85 } else { 0.78 }),
            pri,
        ),
        AlarmState::ClearedUnseen => (
            c.raised.mix(pri, if dark { 0.10 } else { 0.045 }),
            1.5,
            pri.with_alpha(if dark { 0.65 } else { 0.56 }),
            pri,
        ),
        AlarmState::ActiveAck => (
            c.sunken.mix(pri, if dark { 0.10 } else { 0.04 }),
            1.0,
            pri.with_alpha(if dark { 0.42 } else { 0.34 }),
            pri.with_alpha(if dark { 0.55 } else { 0.45 }),
        ),
        AlarmState::Normal => (c.sunken, 1.0, c.line, c.line),
    };

    let top_row = row()
        .w_full()
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(6.0)
        .child(
            row()
                .align(Align::Center)
                .gap(6.0)
                .child(
                    AlarmMark::new(alarm.priority, alarm.state)
                        .size(16.0)
                        .build(cx),
                )
                .child(
                    text(alarm.tag.clone())
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .weight(t.text.weight.semibold)
                        .color(if alarm.state == AlarmState::Normal {
                            c.text_muted
                        } else {
                            c.text_strong
                        })
                        .wrap(false),
                ),
        )
        .child(state_pill(cx, alarm.priority, alarm.state));

    let label_el = text(alarm.label.clone())
        .font_size(t.text.sm.size)
        .weight(if waiting {
            t.text.weight.semibold
        } else {
            t.text.weight.medium
        })
        .color(if alarm.state == AlarmState::Normal {
            c.text_body
        } else {
            c.text_strong
        })
        .wrap(true);

    let reading = if alarm.value.is_empty() {
        "—".to_string()
    } else {
        alarm.value.clone()
    };

    let right_meta = if waiting {
        row()
            .align(Align::Center)
            .gap(3.0)
            .child(icon(Builtin::Check).size(11.5).color(pri_text).el())
            .child(
                text("Ack")
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(pri_text)
                    .wrap(false),
            )
    } else {
        row().align(Align::Center).child(
            text(alarm.area.clone())
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(false),
        )
    };

    let bottom_row = row()
        .w_full()
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(6.0)
        .child(
            text(reading)
                .font_size(t.text.sm.size)
                .family(Family::Mono)
                .weight(t.text.weight.semibold)
                .color(if alarm.state == AlarmState::Normal {
                    c.text_muted
                } else {
                    c.text_strong
                })
                .wrap(false),
        )
        .child(right_meta);

    let tile_key = format!("{parent_key}:tile-{}", alarm.id);
    let mut tile = col()
        .key(tile_key)
        .w(0.0)
        .grow(1.0)
        .min_h(90.0)
        .pad(10.0)
        .gap(6.0)
        .justify(Justify::SpaceBetween)
        .radius(t.radii.medium)
        .fill(base_bg)
        .border(border_w, border_col)
        .child(top_row)
        .child(label_el)
        .child(bottom_row);

    if waiting {
        tile = tile
            .role(Role::Button)
            .label(format!(
                "Acknowledge {} {}: {} ({})",
                alarm.tag,
                alarm.label,
                alarm.priority.label(),
                alarm.state.badge_label()
            ))
            .hover_fill(hover_surface(t, base_bg))
            .pressed_fill(held_surface(t, base_bg))
            .hover_border(hover_border_col)
            .pressed_scale(crate::look::PRESS_SCALE)
            .animate(quick(t));
        if let Some(cb) = on_acknowledge {
            let cb = Rc::clone(cb);
            let id = alarm.id.clone();
            tile = tile.on_press_with(move |s, a| cb(s, a, id.clone()));
        }
        pressable(t, tile, false)
    } else {
        tile.role(Role::Group).label(format!(
            "{} {}: {} ({})",
            alarm.tag,
            alarm.label,
            alarm.priority.label(),
            alarm.state.badge_label()
        ))
    }
}

// ---------------------------------------------------------------------------
// 3. AlarmList (ISA-18.2 operator alarm console table)
// ---------------------------------------------------------------------------

/// Structured ISA-18.2 operator alarm console table with summary header
/// (`N unacknowledged · M active`), priority/waiting filter pills, bulk `Acknowledge all` button,
/// urgency-sorted rows, and per-row `Ack` controls.
pub struct AlarmList<S> {
    key: Key,
    label: String,
    alarms: Vec<Alarm>,
    filter: AlarmFilter,
    on_filter: Option<Handler<S, AlarmFilter>>,
    on_acknowledge: Option<Handler<S, String>>,
    on_acknowledge_all: Option<Action<S>>,
}

impl<S: 'static> AlarmList<S> {
    /// Creates an operator alarm console for `alarms`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        alarms: impl IntoIterator<Item = Alarm>,
    ) -> AlarmList<S> {
        AlarmList {
            key: key.into(),
            label: label.into(),
            alarms: alarms.into_iter().collect(),
            filter: AlarmFilter::All,
            on_filter: None,
            on_acknowledge: None,
            on_acknowledge_all: None,
        }
    }

    /// Sets the active [`AlarmFilter`] pill (default [`AlarmFilter::All`]).
    pub fn filter(mut self, filter: AlarmFilter) -> Self {
        self.filter = filter;
        self
    }

    /// Called when the operator selects a filter pill.
    pub fn on_filter(mut self, f: impl Fn(&mut S, &mut Act, AlarmFilter) + 'static) -> Self {
        self.on_filter = Some(Rc::new(f));
        self
    }

    /// Called with the alarm `id` when the operator presses a row's `Ack` button.
    pub fn on_acknowledge(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_acknowledge = Some(Rc::new(f));
        self
    }

    /// Called when the operator presses the header's bulk `Acknowledge all` button.
    pub fn on_acknowledge_all(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_acknowledge_all = Some(Rc::new(f));
        self
    }

    /// Builds the operator alarm console element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let k = self.key.as_str().to_owned();
        let counts = count_alarms(&self.alarms);
        let visible_indices = filter_alarms(&self.alarms, self.filter);

        // 1. Summary header + bulk Acknowledge all
        let mut ack_all_btn = Button::new(format!("{k}:ack-all"), "Acknowledge all")
            .icon(Builtin::Check)
            .size(ButtonSize::Small)
            .variant(if counts.unacknowledged > 0 {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Outline
            })
            .disabled(counts.unacknowledged == 0);
        if let Some(cb) = self.on_acknowledge_all {
            ack_all_btn = ack_all_btn.on_press(move |s, a| cb(s, a));
        }

        let summary_text = format!(
            "{} unacknowledged · {} active",
            counts.unacknowledged, counts.active
        );
        let header = row()
            .w_full()
            .pad_xy(14.0, 11.0)
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(12.0)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(self.label.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(summary_text)
                            .key(format!("{k}:summary"))
                            .font_size(t.text.xs.size)
                            .color(if counts.unacknowledged > 0 {
                                priority_ink(t, AlarmPriority::Emergency)
                            } else {
                                c.text_muted
                            }),
                    ),
            )
            .child(ack_all_btn.build(cx));

        // 2. Filter pill bar
        let mut filter_bar = row()
            .w_full()
            .pad_xy(14.0, 8.0)
            .gap(6.0)
            .align(Align::Center)
            .fill(c.sunken);

        for f in AlarmFilter::ALL {
            let count = self.alarms.iter().filter(|a| f.matches(a)).count();
            let active = self.filter == f;
            let pill_label = format!("{} ({})", f.label(), count);
            let pill_bg = if active { c.raised } else { Color::TRANSPARENT };
            let mut pill = row()
                .key(format!("{k}:filter-{}", f.id()))
                .role(Role::Button)
                .label(pill_label.clone())
                .selected(active)
                .h(26.0)
                .pad_xy(10.0, 0.0)
                .radius(t.radii.pill)
                .fill(pill_bg)
                .border(
                    1.0,
                    if active {
                        c.line_strong
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(if active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .pressed_fill(if active {
                    held_surface(t, c.raised)
                } else {
                    held(t)
                })
                .pressed_scale(crate::look::PRESS_SCALE)
                .animate(quick(t))
                .align(Align::Center)
                .gap(5.0);

            if let AlarmFilter::Priority(p) = f {
                pill = pill.child(
                    el().size(7.0, 7.0)
                        .radius(t.radii.pill)
                        .fill(priority_color(t, p))
                        .shrink(0.0)
                        .a11y_hidden(true),
                );
            }

            pill = pill.child(
                text(pill_label)
                    .font_size(t.text.xs.size)
                    .weight(if active {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(if active { c.text_strong } else { c.text_muted })
                    .wrap(false),
            );

            if let Some(cb) = &self.on_filter {
                let cb = Rc::clone(cb);
                pill = pill.on_press_with(move |s, a| cb(s, a, f));
            }
            filter_bar = filter_bar.child(pressable(t, pill, false));
        }

        // 3. Table column header strip
        let col_head = |words: &str| {
            text(words)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_muted)
                .wrap(false)
        };
        let table_header = row()
            .w_full()
            .pad_xy(14.0, 7.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken.mix(c.raised, 0.55))
            .child(row().w(94.0).shrink(0.0).child(col_head("Priority")))
            .child(row().w(72.0).shrink(0.0).child(col_head("Tag")))
            .child(row().w(0.0).grow(1.0).child(col_head("Condition")))
            .child(row().w(78.0).shrink(0.0).child(col_head("Area")))
            .child(
                row()
                    .w(74.0)
                    .shrink(0.0)
                    .justify(Justify::End)
                    .child(col_head("Value")),
            )
            .child(
                row()
                    .w(64.0)
                    .shrink(0.0)
                    .justify(Justify::End)
                    .child(col_head("Time")),
            )
            .child(
                row()
                    .w(60.0)
                    .shrink(0.0)
                    .justify(Justify::Center)
                    .child(col_head("State")),
            )
            .child(
                row()
                    .w(56.0)
                    .shrink(0.0)
                    .justify(Justify::End)
                    .child(col_head("Action")),
            );

        // 4. Sorted & filtered rows
        let mut rows_col = col().w_full();
        if visible_indices.is_empty() {
            rows_col = rows_col.child(
                row()
                    .w_full()
                    .pad_xy(14.0, 22.0)
                    .justify(Justify::Center)
                    .align(Align::Center)
                    .gap(6.0)
                    .child(
                        icon(Builtin::CircleCheck)
                            .size(14.0)
                            .color(c.text_muted)
                            .el(),
                    )
                    .child(
                        text("No alarms match the active filter.")
                            .font_size(t.text.sm.size)
                            .color(c.text_muted),
                    ),
            );
        } else {
            let total_rows = visible_indices.len();
            for (pos, idx) in visible_indices.into_iter().enumerate() {
                let alarm = &self.alarms[idx];
                let waiting = needs_acknowledge(alarm.state);
                let pri = priority_color(t, alarm.priority);
                let pri_text = priority_ink(t, alarm.priority);
                let row_bg = match alarm.state {
                    AlarmState::ActiveUnack => c.raised.mix(pri, if dark { 0.11 } else { 0.045 }),
                    AlarmState::ClearedUnseen => {
                        c.raised.mix(pri, if dark { 0.065 } else { 0.025 })
                    }
                    AlarmState::ActiveAck | AlarmState::Normal => c.raised,
                };

                let action_cell = if waiting {
                    let btn_bg = c.raised.mix(pri, if dark { 0.18 } else { 0.08 });
                    let mut ack_btn = row()
                        .key(format!("{k}:ack-{}", alarm.id))
                        .role(Role::Button)
                        .label(format!("Acknowledge {}", alarm.tag))
                        .h(26.0)
                        .pad_xy(10.0, 0.0)
                        .radius(t.radii.small)
                        .fill(btn_bg)
                        .border(1.0, pri.with_alpha(if dark { 0.62 } else { 0.48 }))
                        .hover_fill(hover_surface(t, btn_bg))
                        .pressed_fill(held_surface(t, btn_bg))
                        .hover_border(pri)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .animate(quick(t))
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .child(
                            text("Ack")
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(pri_text)
                                .wrap(false),
                        );
                    if let Some(cb) = &self.on_acknowledge {
                        let cb = Rc::clone(cb);
                        let id = alarm.id.clone();
                        ack_btn = ack_btn.on_press_with(move |s, a| cb(s, a, id.clone()));
                    }
                    row()
                        .w(56.0)
                        .shrink(0.0)
                        .justify(Justify::End)
                        .child(pressable(t, ack_btn, false))
                } else {
                    row()
                        .w(56.0)
                        .shrink(0.0)
                        .justify(Justify::End)
                        .align(Align::Center)
                        .pad_xy(6.0, 0.0)
                        .child(icon(Builtin::Check).size(13.0).color(c.text_faint).el())
                };

                let data_row = row()
                    .key(format!("{k}:row-{}", alarm.id))
                    .role(Role::Row)
                    .label(format!(
                        "{} {} {} {}",
                        alarm.tag,
                        alarm.label,
                        alarm.priority.label(),
                        alarm.state.badge_label()
                    ))
                    .w_full()
                    .min_h(40.0)
                    .pad_xy(14.0, 7.0)
                    .gap(8.0)
                    .align(Align::Center)
                    .fill(row_bg)
                    .hover_fill(hover_surface(t, row_bg))
                    .animate(quick(t))
                    .child(
                        row()
                            .w(94.0)
                            .shrink(0.0)
                            .align(Align::Center)
                            .gap(6.0)
                            .child(
                                AlarmMark::new(alarm.priority, alarm.state)
                                    .size(15.0)
                                    .build(cx),
                            )
                            .child(
                                text(alarm.priority.label())
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(if alarm.state == AlarmState::Normal {
                                        c.text_muted
                                    } else {
                                        pri_text
                                    })
                                    .wrap(false),
                            ),
                    )
                    .child(
                        row().w(72.0).shrink(0.0).child(
                            text(alarm.tag.clone())
                                .font_size(t.text.xs.size)
                                .family(Family::Mono)
                                .weight(t.text.weight.semibold)
                                .color(if alarm.state == AlarmState::Normal {
                                    c.text_muted
                                } else {
                                    c.text_strong
                                })
                                .wrap(false),
                        ),
                    )
                    .child(
                        row().w(0.0).grow(1.0).child(
                            text(alarm.label.clone())
                                .font_size(t.text.sm.size)
                                .weight(if waiting {
                                    t.text.weight.medium
                                } else {
                                    t.text.weight.regular
                                })
                                .color(if alarm.state == AlarmState::Normal {
                                    c.text_muted
                                } else {
                                    c.text_strong
                                })
                                .wrap(true),
                        ),
                    )
                    .child(
                        row().w(78.0).shrink(0.0).child(
                            text(alarm.area.clone())
                                .font_size(t.text.xs.size)
                                .color(c.text_muted)
                                .wrap(false),
                        ),
                    )
                    .child(
                        row().w(74.0).shrink(0.0).justify(Justify::End).child(
                            text(alarm.value.clone())
                                .font_size(t.text.xs.size)
                                .family(Family::Mono)
                                .weight(t.text.weight.medium)
                                .color(if alarm.state == AlarmState::Normal {
                                    c.text_muted
                                } else {
                                    c.text_strong
                                })
                                .wrap(false),
                        ),
                    )
                    .child(
                        row().w(64.0).shrink(0.0).justify(Justify::End).child(
                            text(alarm.timestamp.clone())
                                .font_size(t.text.xs.size)
                                .family(Family::Mono)
                                .color(c.text_muted)
                                .wrap(false),
                        ),
                    )
                    .child(
                        row()
                            .w(60.0)
                            .shrink(0.0)
                            .justify(Justify::Center)
                            .child(state_pill(cx, alarm.priority, alarm.state)),
                    )
                    .child(action_cell);

                rows_col = rows_col.child(data_row);
                if pos + 1 < total_rows {
                    rows_col = rows_col.child(Divider::horizontal().build(cx).a11y_hidden(true));
                }
            }
        }

        let sep = || Divider::horizontal().build(cx).a11y_hidden(true);

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label(self.label)
                .w_full()
                .clip()
                .child(header)
                .child(sep())
                .child(filter_bar)
                .child(sep())
                .child(table_header)
                .child(sep())
                .child(rows_col),
        )
    }
}

// ---------------------------------------------------------------------------
// 4. ConfirmButton (Two-click inline destructive confirmation)
// ---------------------------------------------------------------------------

/// Compact two-click inline destructive confirmation control (complements `HoldToConfirm` and
/// `Popconfirm`).
///
/// - **Unarmed (`armed == false`)**: renders a tonal trigger button (key `self.key`). A single
///   press invokes [`ConfirmButton::on_arm`].
/// - **Armed (`armed == true`)**: transitions inline to a high-contrast confirm button
///   (key `<key>:confirm`) paired with a compact Cancel button (key `<key>:cancel`). Pressing
///   confirm invokes [`ConfirmButton::on_confirm`]; pressing Cancel or `Escape` invokes
///   [`ConfirmButton::on_cancel`].
pub struct ConfirmButton<S> {
    key: Key,
    label: String,
    confirm_label: String,
    cancel_label: String,
    armed: bool,
    glyph: Option<Builtin>,
    tone: Tone,
    size: ButtonSize,
    disabled: bool,
    on_arm: Option<Action<S>>,
    on_confirm: Option<Action<S>>,
    on_cancel: Option<Action<S>>,
}

impl<S: 'static> ConfirmButton<S> {
    /// Creates a two-click inline confirmation button.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        confirm_label: impl Into<String>,
        armed: bool,
    ) -> ConfirmButton<S> {
        ConfirmButton {
            key: key.into(),
            label: label.into(),
            confirm_label: confirm_label.into(),
            cancel_label: "Cancel".to_string(),
            armed,
            glyph: None,
            tone: Tone::Danger,
            size: ButtonSize::Medium,
            disabled: false,
            on_arm: None,
            on_confirm: None,
            on_cancel: None,
        }
    }

    /// Sets the label of the inline cancel button shown when armed (default `"Cancel"`).
    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Sets an optional leading vector icon on the unarmed trigger button.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Sets the semantic [`Tone`] of the trigger and confirm buttons (default [`Tone::Danger`]).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the button height and padding scale (default [`ButtonSize::Medium`]).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Disables pointer and keyboard interaction when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called when the unarmed trigger is pressed to arm confirmation.
    pub fn on_arm(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_arm = Some(Rc::new(f));
        self
    }

    /// Called when the armed confirm button is pressed.
    pub fn on_confirm(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    /// Called when Cancel or `Escape` is pressed while armed.
    pub fn on_cancel(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    /// Builds the inline two-click confirmation element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let k = self.key.as_str().to_owned();
        let h = self.size.height();
        let pad_x = self.size.pad(t);
        let radius = self.size.radius(t);
        let text_size = self.size.text(t).max(t.text.xs.size);
        let glyph_size = self.size.glyph();

        if !self.armed {
            let accent = tone_color(t, self.tone);
            let trigger_ink = match self.tone {
                Tone::Neutral => c.text_strong,
                Tone::Accent => c.text_strong,
                Tone::Danger => c.danger.mix(c.text_strong, if dark { 0.10 } else { 0.18 }),
                Tone::Warning => c.warning.mix(c.text_strong, if dark { 0.12 } else { 0.42 }),
                Tone::Success => tone_ink(t, Tone::Success),
            };
            let trigger_border = if self.tone == Tone::Neutral || self.tone == Tone::Accent {
                c.line_strong
            } else {
                accent.with_alpha(if dark { 0.58 } else { 0.48 })
            };
            let hover_bg = if self.tone == Tone::Neutral || self.tone == Tone::Accent {
                hover_surface(t, c.raised)
            } else {
                c.raised.mix(accent, if dark { 0.16 } else { 0.08 })
            };
            let pressed_bg = if self.tone == Tone::Neutral || self.tone == Tone::Accent {
                held_surface(t, c.raised)
            } else {
                c.raised.mix(accent, if dark { 0.25 } else { 0.14 })
            };

            let mut btn = row()
                .key(self.key)
                .role(Role::Button)
                .label(self.label.clone())
                .h(h)
                .pad_xy(pad_x, 0.0)
                .shrink(0.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .gap(6.0)
                .radius(radius)
                .fill(c.raised)
                .border(1.0, trigger_border)
                .animate(quick(t));

            if !self.disabled {
                btn = btn
                    .hover_fill(hover_bg)
                    .pressed_fill(pressed_bg)
                    .hover_border(if self.tone == Tone::Neutral || self.tone == Tone::Accent {
                        c.text_muted
                    } else {
                        accent
                    })
                    .pressed_scale(crate::look::PRESS_SCALE);
                if let Some(cb) = self.on_arm {
                    btn = btn.on_press_with(move |s, a| cb(s, a));
                }
            }

            if let Some(g) = self.glyph {
                btn = btn.child(icon(g).size(glyph_size).color(trigger_ink).el().shrink(0.0));
            }
            btn = btn.child(
                text(self.label)
                    .font_size(text_size)
                    .weight(t.text.weight.medium)
                    .color(trigger_ink)
                    .wrap(false),
            );
            return pressable(t, btn, self.disabled);
        }

        // Armed inline pair: high-contrast Confirm + compact Cancel (Escape disarms both).
        let solid_fill = match self.tone {
            Tone::Danger => {
                if dark {
                    c.danger.mix(Color::BLACK, 0.30)
                } else {
                    c.danger
                }
            }
            Tone::Warning => {
                if dark {
                    c.warning
                } else {
                    c.warning.mix(Color::BLACK, 0.24)
                }
            }
            Tone::Success => {
                if dark {
                    c.success.mix(Color::BLACK, 0.28)
                } else {
                    c.success
                }
            }
            Tone::Accent => c.accent,
            Tone::Neutral => c.text_strong,
        };
        let solid_ink = if self.tone == Tone::Accent {
            c.on_accent
        } else {
            contrast_ink(solid_fill)
        };
        let solid_hover = if solid_fill.luminance() > 0.36 {
            solid_fill.mix(Color::BLACK, 0.10)
        } else if solid_fill.luminance() < 0.04 {
            solid_fill.mix(Color::WHITE, 0.14)
        } else {
            solid_fill.mix(Color::BLACK, 0.14)
        };
        let solid_pressed = if solid_fill.luminance() < 0.04 {
            solid_fill.mix(Color::WHITE, 0.22)
        } else {
            solid_fill.mix(Color::BLACK, 0.24)
        };

        let confirm_glyph = if self.tone == Tone::Danger || self.tone == Tone::Warning {
            Builtin::Warning
        } else {
            Builtin::Check
        };

        let mut confirm_btn = row()
            .key(format!("{k}:confirm"))
            .role(Role::Button)
            .label(self.confirm_label.clone())
            .h(h)
            .pad_xy(pad_x, 0.0)
            .shrink(0.0)
            .align(Align::Center)
            .justify(Justify::Center)
            .gap(6.0)
            .radius(radius)
            .fill(solid_fill)
            .animate(quick(t))
            .child(
                icon(confirm_glyph)
                    .size(glyph_size)
                    .color(solid_ink)
                    .el()
                    .shrink(0.0),
            )
            .child(
                text(self.confirm_label)
                    .font_size(text_size)
                    .weight(t.text.weight.semibold)
                    .color(solid_ink)
                    .wrap(false),
            );

        let mut cancel_btn = row()
            .key(format!("{k}:cancel"))
            .role(Role::Button)
            .label(self.cancel_label.clone())
            .h(h)
            .pad_xy((pad_x - 2.0).max(10.0), 0.0)
            .shrink(0.0)
            .align(Align::Center)
            .justify(Justify::Center)
            .gap(4.0)
            .radius(radius)
            .fill(c.raised)
            .border(1.0, c.line_strong)
            .animate(quick(t))
            .child(
                text(self.cancel_label)
                    .font_size(text_size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .wrap(false),
            );

        if !self.disabled {
            confirm_btn = confirm_btn
                .hover_fill(solid_hover)
                .pressed_fill(solid_pressed)
                .pressed_scale(crate::look::PRESS_SCALE);
            cancel_btn = cancel_btn
                .hover_fill(hover_surface(t, c.raised))
                .pressed_fill(held_surface(t, c.raised))
                .hover_border(c.text_muted)
                .pressed_scale(crate::look::PRESS_SCALE);

            if let Some(cb) = self.on_confirm {
                confirm_btn = confirm_btn.on_press_with(move |s, a| cb(s, a));
            }
            if let Some(cancel_cb) = self.on_cancel {
                let esc_confirm = Rc::clone(&cancel_cb);
                let esc_cancel = Rc::clone(&cancel_cb);
                let press_cancel = Rc::clone(&cancel_cb);
                confirm_btn = confirm_btn.on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.key == "Escape" {
                        esc_confirm(s, a);
                        true
                    } else {
                        false
                    }
                });
                cancel_btn = cancel_btn
                    .on_press_with(move |s, a| press_cancel(s, a))
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        if ev.key == "Escape" {
                            esc_cancel(s, a);
                            true
                        } else {
                            false
                        }
                    });
            }
        }

        let armed_tint = tone_tint(t, self.tone);
        row()
            .key(format!("{k}:armed"))
            .role(Role::Group)
            .label(format!("Confirm {}", self.label))
            .shrink(0.0)
            .pad(3.0)
            .gap(6.0)
            .align(Align::Center)
            .radius(radius + 3.0)
            .fill(c.raised.mix(armed_tint.with_alpha(1.0), armed_tint.a * 0.7))
            .border(
                1.0,
                if self.tone == Tone::Neutral || self.tone == Tone::Accent {
                    c.line_strong
                } else {
                    tone_color(t, self.tone).with_alpha(if dark { 0.45 } else { 0.35 })
                },
            )
            .child(pressable(t, confirm_btn, self.disabled))
            .child(pressable(t, cancel_btn, self.disabled))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_alarms() -> Vec<Alarm> {
        vec![
            Alarm::new(
                "norm-1",
                "NET-11",
                "Telemetry uplink",
                AlarmPriority::Low,
                AlarmState::Normal,
            )
            .area("Network")
            .value("12 ms")
            .timestamp("21:35:00"),
            Alarm::new(
                "ack-hi",
                "SYNC-07",
                "VBlank phase drift",
                AlarmPriority::High,
                AlarmState::ActiveAck,
            )
            .area("Display")
            .value("0.42 ms")
            .timestamp("21:39:04"),
            Alarm::new(
                "rtn-med",
                "MEM-02",
                "Atlas slab pressure",
                AlarmPriority::Medium,
                AlarmState::ClearedUnseen,
            )
            .area("Memory")
            .value("88.5 %")
            .timestamp("21:40:19"),
            Alarm::new(
                "unack-hi",
                "THERM-04",
                "Die temp threshold",
                AlarmPriority::High,
                AlarmState::ActiveUnack,
            )
            .area("Thermal")
            .value("91.2 C")
            .timestamp("21:41:53"),
            Alarm::new(
                "unack-emg",
                "GPU-01",
                "Metal command queue stall",
                AlarmPriority::Emergency,
                AlarmState::ActiveUnack,
            )
            .area("Renderer")
            .value("18.4 ms")
            .timestamp("21:42:08"),
            Alarm::new(
                "rtn-lo",
                "IO-03",
                "Shader cache miss",
                AlarmPriority::Low,
                AlarmState::ClearedUnseen,
            )
            .area("Storage")
            .value("14 / s")
            .timestamp("21:37:41"),
        ]
    }

    #[test]
    fn needs_acknowledge_matches_waiting_states_only() {
        assert!(needs_acknowledge(AlarmState::ActiveUnack));
        assert!(needs_acknowledge(AlarmState::ClearedUnseen));
        assert!(!needs_acknowledge(AlarmState::ActiveAck));
        assert!(!needs_acknowledge(AlarmState::Normal));
    }

    #[test]
    fn acknowledge_alarm_follows_isa_18_2_transitions() {
        assert_eq!(
            acknowledge_alarm(AlarmState::ActiveUnack),
            AlarmState::ActiveAck
        );
        assert_eq!(
            acknowledge_alarm(AlarmState::ClearedUnseen),
            AlarmState::Normal
        );
        assert_eq!(
            acknowledge_alarm(AlarmState::ActiveAck),
            AlarmState::ActiveAck
        );
        assert_eq!(acknowledge_alarm(AlarmState::Normal), AlarmState::Normal);
    }

    #[test]
    fn count_alarms_tallies_every_bucket_accurately() {
        let alarms = sample_alarms();
        let counts = count_alarms(&alarms);
        assert_eq!(
            counts,
            AlarmCounts {
                total: 6,
                unacknowledged: 4,
                active: 3,
                cleared_unseen: 2,
                normal: 1,
            }
        );

        assert_eq!(count_alarms(&[]), AlarmCounts::default());
    }

    #[test]
    fn sort_alarms_orders_by_state_then_priority_stably() {
        let alarms = sample_alarms();
        let order = sort_alarms(&alarms);
        let ids: Vec<&str> = order.iter().map(|&i| alarms[i].id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "unack-emg", // ActiveUnack + Emergency
                "unack-hi",  // ActiveUnack + High
                "rtn-med",   // ClearedUnseen + Medium
                "rtn-lo",    // ClearedUnseen + Low
                "ack-hi",    // ActiveAck + High
                "norm-1",    // Normal + Low
            ]
        );
    }

    #[test]
    fn sort_alarms_breaks_equal_state_and_priority_by_original_index() {
        let alarms = vec![
            Alarm::new(
                "a",
                "A-1",
                "First",
                AlarmPriority::High,
                AlarmState::ActiveUnack,
            ),
            Alarm::new(
                "b",
                "B-1",
                "Second",
                AlarmPriority::High,
                AlarmState::ActiveUnack,
            ),
            Alarm::new(
                "c",
                "C-1",
                "Third",
                AlarmPriority::High,
                AlarmState::ActiveUnack,
            ),
        ];
        assert_eq!(sort_alarms(&alarms), vec![0, 1, 2]);
    }

    #[test]
    fn filter_alarms_respects_all_waiting_and_priority_variants() {
        let alarms = sample_alarms();
        let waiting: Vec<&str> = filter_alarms(&alarms, AlarmFilter::Waiting)
            .into_iter()
            .map(|i| alarms[i].id.as_str())
            .collect();
        assert_eq!(waiting, vec!["unack-emg", "unack-hi", "rtn-med", "rtn-lo"]);

        let highs: Vec<&str> = filter_alarms(&alarms, AlarmFilter::Priority(AlarmPriority::High))
            .into_iter()
            .map(|i| alarms[i].id.as_str())
            .collect();
        assert_eq!(highs, vec!["unack-hi", "ack-hi"]);

        assert_eq!(filter_alarms(&alarms, AlarmFilter::All).len(), alarms.len());
    }

    #[test]
    fn alarm_mark_guards_non_finite_size() {
        let m = AlarmMark::new(AlarmPriority::Emergency, AlarmState::ActiveUnack).size(f32::NAN);
        assert_eq!(m.size, 18.0);
        let clamped_low = AlarmMark::new(AlarmPriority::Low, AlarmState::Normal).size(2.0);
        assert_eq!(clamped_low.size, 12.0);
        let clamped_high = AlarmMark::new(AlarmPriority::High, AlarmState::ActiveAck).size(999.0);
        assert_eq!(clamped_high.size, 64.0);
    }

    #[test]
    fn confirm_button_defaults_and_builder_fields() {
        let cb = ConfirmButton::<()>::new("del", "Delete cluster", "Confirm delete?", false)
            .icon(Builtin::Trash)
            .tone(Tone::Danger)
            .cancel_label("Keep")
            .size(ButtonSize::Small);
        assert!(!cb.armed);
        assert_eq!(cb.label, "Delete cluster");
        assert_eq!(cb.confirm_label, "Confirm delete?");
        assert_eq!(cb.cancel_label, "Keep");
        assert_eq!(cb.glyph, Some(Builtin::Trash));
        assert_eq!(cb.tone, Tone::Danger);
        assert_eq!(cb.size, ButtonSize::Small);
    }
}
