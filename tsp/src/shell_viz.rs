//! ShellViz presentation data model and deterministic playback timeline state.

use serde_json::{Map, Value};

use crate::protocol::ProtocolError;

/// Duration in milliseconds of the completion glow trail after a row finishes.
pub const TRAIL_DURATION_MS: u64 = 500;

/// Minimum allowed playback speed multiplier.
pub const MIN_PLAYBACK_SPEED: f32 = 0.1;

/// Maximum allowed playback speed multiplier.
pub const MAX_PLAYBACK_SPEED: f32 = 8.0;

/// Maximum rows accepted when parsing a [`ShellVizPresentation`] from JSON.
pub const MAX_SHELL_VIZ_ROWS: usize = 4_000;

/// Display mode for a [`ShellVizPresentation`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShellVizMode {
    /// Original shell pipeline syntax.
    #[default]
    Raw,
    /// Annotated pseudocode translation.
    Pseudo,
}

impl ShellVizMode {
    /// Canonical wire string for this mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Pseudo => "pseudo",
        }
    }

    /// Parses a wire string into a [`ShellVizMode`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "raw" => Some(Self::Raw),
            "pseudo" => Some(Self::Pseudo),
            _ => None,
        }
    }
}

/// Visibility toggles for optional ShellViz annotation layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellVizLayers {
    /// Highlight syntactic token colors.
    pub color: bool,
    /// Show inline execution metadata and badges.
    pub inline: bool,
    /// Highlight recognized shell idioms.
    pub idioms: bool,
    /// Display side effects (files, network, processes).
    pub effects: bool,
    /// Unwrap nested subshells and pipelines onto separate lines.
    pub unwrap: bool,
}

impl Default for ShellVizLayers {
    fn default() -> Self {
        Self {
            color: true,
            inline: true,
            idioms: true,
            effects: true,
            unwrap: false,
        }
    }
}

impl ShellVizLayers {
    /// Serializes layer flags to JSON.
    #[must_use]
    pub fn to_json(self) -> Value {
        let mut obj = Map::new();
        obj.insert("color".to_string(), Value::Bool(self.color));
        obj.insert("inline".to_string(), Value::Bool(self.inline));
        obj.insert("idioms".to_string(), Value::Bool(self.idioms));
        obj.insert("effects".to_string(), Value::Bool(self.effects));
        obj.insert("unwrap".to_string(), Value::Bool(self.unwrap));
        Value::Object(obj)
    }

    /// Parses layer flags from JSON, defaulting unspecified fields.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("shell_viz layers must be a JSON object".to_string()))?;
        let d = Self::default();
        Ok(Self {
            color: obj.get("color").and_then(Value::as_bool).unwrap_or(d.color),
            inline: obj
                .get("inline")
                .and_then(Value::as_bool)
                .unwrap_or(d.inline),
            idioms: obj
                .get("idioms")
                .and_then(Value::as_bool)
                .unwrap_or(d.idioms),
            effects: obj
                .get("effects")
                .and_then(Value::as_bool)
                .unwrap_or(d.effects),
            unwrap: obj
                .get("unwrap")
                .and_then(Value::as_bool)
                .unwrap_or(d.unwrap),
        })
    }
}

/// Execution lifecycle state of a single shell command row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShellState {
    /// Not yet started.
    #[default]
    Pending,
    /// Currently executing.
    Running,
    /// Completed with zero exit status.
    Ok,
    /// Completed with non-zero exit status or error.
    Fail,
    /// Skipped due to short-circuit or conditional branch.
    Skipped,
}

impl ShellState {
    /// Canonical wire string for this execution state.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Ok => "ok",
            Self::Fail => "fail",
            Self::Skipped => "skipped",
        }
    }

    /// Parses a wire string into a [`ShellState`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "running" => Some(Self::Running),
            "ok" => Some(Self::Ok),
            "fail" => Some(Self::Fail),
            "skipped" => Some(Self::Skipped),
            _ => None,
        }
    }
}

/// Syntax-annotated token segment within a [`ShellVizRow`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellVizSegment {
    /// Literal source text of the segment.
    pub text: String,
    /// Semantic token role (e.g. `"cmd"`, `"flag"`, `"pipe"`, `"path"`).
    pub kind: String,
    /// Optional token color key or hex string.
    pub color: Option<String>,
    /// Optional explanatory hover tooltip text.
    pub tooltip: Option<String>,
}

impl ShellVizSegment {
    /// Serializes this segment to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("text".to_string(), Value::String(self.text.clone()));
        obj.insert("kind".to_string(), Value::String(self.kind.clone()));
        if let Some(c) = &self.color {
            obj.insert("color".to_string(), Value::String(c.clone()));
        }
        if let Some(t) = &self.tooltip {
            obj.insert("tooltip".to_string(), Value::String(t.clone()));
        }
        Value::Object(obj)
    }

    /// Parses a [`ShellVizSegment`] from JSON.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("shell_viz segment must be a JSON object".to_string()))?;
        let text = obj
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| ProtocolError("segment requires string 'text'".to_string()))?
            .to_string();
        let kind = obj
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("plain")
            .to_string();
        let color = obj.get("color").and_then(Value::as_str).map(str::to_string);
        let tooltip = obj
            .get("tooltip")
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(Self {
            text,
            kind,
            color,
            tooltip,
        })
    }
}

/// Side effect observed during a command row's execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellVizEffect {
    /// Effect category (e.g. `"fs_write"`, `"env_set"`, `"net"`).
    pub kind: String,
    /// Resource target (e.g. file path or variable name).
    pub target: String,
    /// Optional extra detail text.
    pub detail: Option<String>,
}

impl ShellVizEffect {
    /// Serializes this effect to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("kind".to_string(), Value::String(self.kind.clone()));
        obj.insert("target".to_string(), Value::String(self.target.clone()));
        if let Some(d) = &self.detail {
            obj.insert("detail".to_string(), Value::String(d.clone()));
        }
        Value::Object(obj)
    }

    /// Parses a [`ShellVizEffect`] from JSON.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("shell_viz effect must be a JSON object".to_string()))?;
        let kind = obj
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| ProtocolError("effect requires string 'kind'".to_string()))?
            .to_string();
        let target = obj
            .get("target")
            .and_then(Value::as_str)
            .ok_or_else(|| ProtocolError("effect requires string 'target'".to_string()))?
            .to_string();
        let detail = obj
            .get("detail")
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(Self {
            kind,
            target,
            detail,
        })
    }
}

/// Watched variable or expression snapshot attached to a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellVizWatch {
    /// Watched variable or expression name.
    pub name: String,
    /// Observed value after this step.
    pub value: String,
    /// Whether the value changed compared to the previous step.
    pub changed: bool,
}

impl ShellVizWatch {
    /// Serializes this watch entry to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("name".to_string(), Value::String(self.name.clone()));
        obj.insert("value".to_string(), Value::String(self.value.clone()));
        obj.insert("changed".to_string(), Value::Bool(self.changed));
        Value::Object(obj)
    }

    /// Parses a [`ShellVizWatch`] from JSON.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("shell_viz watch must be a JSON object".to_string()))?;
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| ProtocolError("watch requires string 'name'".to_string()))?
            .to_string();
        let value = obj
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let changed = obj.get("changed").and_then(Value::as_bool).unwrap_or(false);
        Ok(Self {
            name,
            value,
            changed,
        })
    }
}

/// Single step/row in a [`ShellVizPresentation`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellVizRow {
    /// Stable identifier of the row.
    pub id: String,
    /// Zero-based row index.
    pub index: usize,
    /// Raw shell source line.
    pub raw: String,
    /// Human-readable pseudocode equivalent.
    pub pseudo: String,
    /// Syntax-annotated segments for rendering.
    pub segments: Vec<ShellVizSegment>,
    /// Final or live execution state.
    pub state: ShellState,
    /// Process exit status, if finished.
    pub exit_code: Option<i32>,
    /// Start timestamp relative to presentation start, in milliseconds.
    pub started_ms: Option<u64>,
    /// Completion timestamp relative to presentation start, in milliseconds.
    pub completed_ms: Option<u64>,
    /// Observed side effects for this row.
    pub effects: Vec<ShellVizEffect>,
    /// Observed watched variable values for this row.
    pub watches: Vec<ShellVizWatch>,
    /// Optional captured stdout/stderr excerpt.
    pub output: Option<String>,
}

impl ShellVizRow {
    /// Returns the elapsed execution duration in milliseconds if both timestamps exist.
    #[must_use]
    pub fn duration_ms(&self) -> Option<u64> {
        Some(self.completed_ms?.saturating_sub(self.started_ms?))
    }

    /// Serializes this row to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("id".to_string(), Value::String(self.id.clone()));
        obj.insert("index".to_string(), Value::from(self.index as u64));
        obj.insert("raw".to_string(), Value::String(self.raw.clone()));
        obj.insert("pseudo".to_string(), Value::String(self.pseudo.clone()));
        obj.insert(
            "segments".to_string(),
            Value::Array(self.segments.iter().map(ShellVizSegment::to_json).collect()),
        );
        obj.insert(
            "state".to_string(),
            Value::String(self.state.as_str().to_string()),
        );
        if let Some(code) = self.exit_code {
            obj.insert("exit_code".to_string(), Value::from(code));
        }
        if let Some(ms) = self.started_ms {
            obj.insert("started_ms".to_string(), Value::from(ms));
        }
        if let Some(ms) = self.completed_ms {
            obj.insert("completed_ms".to_string(), Value::from(ms));
        }
        if !self.effects.is_empty() {
            obj.insert(
                "effects".to_string(),
                Value::Array(self.effects.iter().map(ShellVizEffect::to_json).collect()),
            );
        }
        if !self.watches.is_empty() {
            obj.insert(
                "watches".to_string(),
                Value::Array(self.watches.iter().map(ShellVizWatch::to_json).collect()),
            );
        }
        if let Some(out) = &self.output {
            obj.insert("output".to_string(), Value::String(out.clone()));
        }
        Value::Object(obj)
    }

    /// Parses a [`ShellVizRow`] from JSON.
    pub fn from_json(value: &Value, default_index: usize) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("shell_viz row must be a JSON object".to_string()))?;
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("row-{default_index}"));
        let index = obj
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            .unwrap_or(default_index);
        let raw = obj
            .get("raw")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let pseudo = obj
            .get("pseudo")
            .and_then(Value::as_str)
            .unwrap_or(&raw)
            .to_string();
        let mut segments = Vec::new();
        if let Some(arr) = obj.get("segments").and_then(Value::as_array) {
            for s in arr {
                segments.push(ShellVizSegment::from_json(s)?);
            }
        }
        let state = match obj.get("state").and_then(Value::as_str) {
            Some(s) => ShellState::parse(s)
                .ok_or_else(|| ProtocolError(format!("unknown shell state '{s}'")))?,
            None => ShellState::Pending,
        };
        let exit_code = obj
            .get("exit_code")
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok());
        let started_ms = obj.get("started_ms").and_then(Value::as_u64);
        let completed_ms = obj.get("completed_ms").and_then(Value::as_u64);
        let mut effects = Vec::new();
        if let Some(arr) = obj.get("effects").and_then(Value::as_array) {
            for e in arr {
                effects.push(ShellVizEffect::from_json(e)?);
            }
        }
        let mut watches = Vec::new();
        if let Some(arr) = obj.get("watches").and_then(Value::as_array) {
            for w in arr {
                watches.push(ShellVizWatch::from_json(w)?);
            }
        }
        let output = obj
            .get("output")
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(Self {
            id,
            index,
            raw,
            pseudo,
            segments,
            state,
            exit_code,
            started_ms,
            completed_ms,
            effects,
            watches,
            output,
        })
    }
}

/// Complete ShellViz presentation payload describing a shell script or pipeline run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellVizPresentation {
    /// Optional presentation title.
    pub title: Option<String>,
    /// Active source display mode.
    pub mode: ShellVizMode,
    /// Active annotation layers.
    pub layers: ShellVizLayers,
    /// Ordered command steps.
    pub rows: Vec<ShellVizRow>,
    /// Total timeline duration in milliseconds.
    pub total_duration_ms: u64,
}

impl ShellVizPresentation {
    /// Computes the effective [`ShellState`] of `row` at playback timestamp `time_ms`.
    #[must_use]
    pub fn row_state_at(row: &ShellVizRow, time_ms: u64) -> ShellState {
        if row.state == ShellState::Skipped {
            return ShellState::Skipped;
        }
        match (row.started_ms, row.completed_ms) {
            (Some(start), Some(done)) => {
                if time_ms < start {
                    ShellState::Pending
                } else if time_ms < done {
                    ShellState::Running
                } else {
                    row.state
                }
            }
            (Some(start), None) => {
                if time_ms < start {
                    ShellState::Pending
                } else {
                    row.state
                }
            }
            _ => row.state,
        }
    }

    /// Returns the index of the row actively running or most recently completed at `time_ms`.
    #[must_use]
    pub fn active_row_at(&self, time_ms: u64) -> Option<usize> {
        let mut last_started = None;
        for (idx, row) in self.rows.iter().enumerate() {
            if let Some(start) = row.started_ms
                && start <= time_ms
            {
                last_started = Some(idx);
                if row.completed_ms.is_none_or(|done| time_ms < done) {
                    return Some(idx);
                }
            }
        }
        last_started
    }

    /// Serializes this presentation to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        if let Some(title) = &self.title {
            obj.insert("title".to_string(), Value::String(title.clone()));
        }
        obj.insert(
            "mode".to_string(),
            Value::String(self.mode.as_str().to_string()),
        );
        obj.insert("layers".to_string(), self.layers.to_json());
        obj.insert(
            "rows".to_string(),
            Value::Array(self.rows.iter().map(ShellVizRow::to_json).collect()),
        );
        obj.insert(
            "total_duration_ms".to_string(),
            Value::from(self.total_duration_ms),
        );
        Value::Object(obj)
    }

    /// Parses a [`ShellVizPresentation`] from JSON.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value.as_object().ok_or_else(|| {
            ProtocolError("shell_viz presentation must be a JSON object".to_string())
        })?;
        let title = obj.get("title").and_then(Value::as_str).map(str::to_string);
        let mode = match obj.get("mode").and_then(Value::as_str) {
            Some(m) => ShellVizMode::parse(m)
                .ok_or_else(|| ProtocolError(format!("unknown shell_viz mode '{m}'")))?,
            None => ShellVizMode::Raw,
        };
        let layers = match obj.get("layers") {
            Some(v) => ShellVizLayers::from_json(v)?,
            None => ShellVizLayers::default(),
        };
        let mut rows = Vec::new();
        if let Some(arr) = obj.get("rows").and_then(Value::as_array) {
            if arr.len() > MAX_SHELL_VIZ_ROWS {
                return Err(ProtocolError(format!(
                    "shell_viz row count ({}) exceeds limit ({MAX_SHELL_VIZ_ROWS})",
                    arr.len()
                )));
            }
            rows.reserve(arr.len());
            for (idx, item) in arr.iter().enumerate() {
                rows.push(ShellVizRow::from_json(item, idx)?);
            }
        }
        let derived_total = rows
            .iter()
            .filter_map(|r| r.completed_ms.or(r.started_ms))
            .max()
            .unwrap_or(0);
        let total_duration_ms = obj
            .get("total_duration_ms")
            .and_then(Value::as_u64)
            .unwrap_or(derived_total);
        Ok(Self {
            title,
            mode,
            layers,
            rows,
            total_duration_ms,
        })
    }
}

/// Deterministic timeline playback controller for a [`ShellVizPresentation`].
#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackState {
    /// Whether playback is currently advancing.
    pub playing: bool,
    /// Whether playback is pinned to the live tail of the presentation.
    pub live: bool,
    /// Playback speed multiplier, clamped to `[MIN_PLAYBACK_SPEED, MAX_PLAYBACK_SPEED]`.
    pub speed: f32,
    /// Current timeline playhead position in milliseconds.
    pub position_ms: u64,
    /// Total duration of the timeline in milliseconds.
    pub duration_ms: u64,
    /// Currently selected row index, if any.
    pub selected_row: Option<usize>,
}

impl PlaybackState {
    /// Creates a paused [`PlaybackState`] positioned at `0 ms`.
    #[must_use]
    pub fn new(duration_ms: u64) -> Self {
        Self {
            playing: false,
            live: false,
            speed: 1.0,
            position_ms: 0,
            duration_ms,
            selected_row: None,
        }
    }

    /// Starts forward timeline playback from the current playhead.
    pub fn play(&mut self) {
        if self.position_ms >= self.duration_ms && self.duration_ms > 0 {
            self.position_ms = 0;
        }
        self.playing = true;
        self.live = false;
    }

    /// Pauses playback at the current playhead.
    pub fn pause(&mut self) {
        self.playing = false;
        self.live = false;
    }

    /// Steps the selected row by `delta` (`+1` next, `-1` previous) and moves the playhead.
    pub fn step(&mut self, rows: &[ShellVizRow], delta: isize) {
        self.playing = false;
        self.live = false;
        if rows.is_empty() {
            self.selected_row = None;
            return;
        }
        let max_idx = (rows.len() - 1) as isize;
        let current = self
            .selected_row
            .map(|i| i as isize)
            .unwrap_or(if delta >= 0 { -1 } else { rows.len() as isize });
        let next = current.saturating_add(delta).clamp(0, max_idx) as usize;
        self.selected_row = Some(next);
        if let Some(ts) = rows[next].completed_ms.or(rows[next].started_ms) {
            self.position_ms = ts.min(self.duration_ms);
        }
    }

    /// Resets playback to `0 ms`, paused, with no row selected.
    pub fn reset(&mut self) {
        self.playing = false;
        self.live = false;
        self.position_ms = 0;
        self.selected_row = None;
    }

    /// Toggles live-follow mode; enabling live jumps to `duration_ms`.
    pub fn set_live(&mut self, live: bool) {
        self.live = live;
        if live {
            self.playing = false;
            self.position_ms = self.duration_ms;
        }
    }

    /// Updates playback speed, replacing non-finite values with `1.0` and clamping to valid bounds.
    pub fn set_speed(&mut self, speed: f32) {
        if !speed.is_finite() {
            self.speed = 1.0;
        } else {
            self.speed = speed.clamp(MIN_PLAYBACK_SPEED, MAX_PLAYBACK_SPEED);
        }
    }

    /// Seeks the playhead to `ms`, clamped to `0..=duration_ms`.
    pub fn seek(&mut self, ms: u64) {
        self.live = false;
        self.position_ms = ms.min(self.duration_ms);
    }

    /// Advances the playhead by `dt_ms` wall-clock milliseconds when playing.
    pub fn advance(&mut self, dt_ms: u64) {
        if !self.playing {
            return;
        }
        let scaled = ((dt_ms as f64) * f64::from(self.speed)).round();
        let delta = if scaled.is_finite() && scaled > 0.0 {
            scaled as u64
        } else {
            0
        };
        let next = self.position_ms.saturating_add(delta);
        if next >= self.duration_ms {
            self.position_ms = self.duration_ms;
            self.playing = false;
        } else {
            self.position_ms = next;
        }
    }

    /// Selects a row index if within `0..row_count`, or clears selection when `None`.
    pub fn select_row(&mut self, index: Option<usize>, row_count: usize) {
        self.selected_row = index.filter(|&i| i < row_count);
    }

    /// Computes the 500 ms completion glow trail alpha in `[0.0, 1.0]` for a row finished at `row_completed_ms`.
    #[must_use]
    pub fn trail_alpha(row_completed_ms: u64, now_ms: u64) -> f32 {
        if now_ms < row_completed_ms {
            return 0.0;
        }
        let elapsed = now_ms - row_completed_ms;
        if elapsed >= TRAIL_DURATION_MS {
            return 0.0;
        }
        1.0 - (elapsed as f32 / TRAIL_DURATION_MS as f32)
    }
}
