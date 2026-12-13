//! Semantic shell execution timeline and pipeline visualization: [`ShellViz`], [`ShellVizModel`],
//! and [`ShellVizLabels`].
//!
//! Renders [`weft_tsp::ShellVizPresentation`] with a Raw ↔ Pseudo syntax toggle, five toggleable
//! annotation layers (`color`, `inline`, `idioms`, `effects`, `unwrap`), indented AST rows with
//! gutter execution marks (`Pending`, `Running`, `Ok`, `Fail`, `Skipped`), 500 ms completion trail
//! highlights (`PlaybackState::trail_alpha`, honoring [`Cx::reduced_motion`]), inline
//! `‹ name = value ›` variable watch pills, effect glyph badges with tooltips, playback transport
//! controls (`play`/`pause`, `step`, `reset`, `live`, speed selector, timeline scrubber), an
//! optional detail inspector panel, and compact `preview(n)` embed mode.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cursor, Cx, El, Family, Justify, Key, Line, Role, Span,
    Theme, col, el, icon, list, rich, row, span, text, wrap_row,
};
use weft_tsp::{
    PlaybackState, ShellState, ShellVizEffect, ShellVizLayers, ShellVizMode, ShellVizPresentation,
    ShellVizRow, ShellVizSegment, ShellVizWatch,
};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::choice::{Choice, Tone};
use crate::divider::Divider;
use crate::look::{
    Handler, hover, hover_selected, quick, selected_fill, tone_color, tone_ink, tone_tint,
};
use crate::segmented::Segmented;
use crate::slider::{Slider, SliderEvent, SliderModel};
use crate::tag::{Tag, TagSize};

/// Minimum WCAG AA contrast ratio enforced on syntax token colors.
const MIN_TOKEN_CONTRAST: f32 = 4.5;

/// Caller-supplied visible and accessible strings for [`ShellViz`].
///
/// The kit carries no built-in English strings; pass every label and speed display text through
/// this struct.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShellVizLabels {
    /// Accessible name and fallback header title when `presentation.title` is `None`.
    pub title: String,
    /// Accessible label for the Raw / Pseudo mode switcher.
    pub mode_group: String,
    /// Label for [`ShellVizMode::Raw`].
    pub mode_raw: String,
    /// Label for [`ShellVizMode::Pseudo`].
    pub mode_pseudo: String,
    /// Accessible label for the five layer toggle chips.
    pub layers_group: String,
    /// Label for the `color` syntax layer chip.
    pub layer_color: String,
    /// Label for the `inline` watch/metadata layer chip.
    pub layer_inline: String,
    /// Label for the `idioms` idiom-highlight layer chip.
    pub layer_idioms: String,
    /// Label for the `effects` side-effects layer chip.
    pub layer_effects: String,
    /// Label for the `unwrap` pipeline-unwrap layer chip.
    pub layer_unwrap: String,
    /// Accessible label for the play button.
    pub play: String,
    /// Accessible label for the pause button.
    pub pause: String,
    /// Accessible label for stepping to the previous command row.
    pub step_back: String,
    /// Accessible label for stepping to the next command row.
    pub step_forward: String,
    /// Accessible label for resetting playback to `0`.
    pub reset: String,
    /// Label for the live-tail toggle button.
    pub live: String,
    /// Accessible label for the timeline scrubber slider.
    pub scrubber: String,
    /// Accessible label for the playback speed selector.
    pub speed_group: String,
    /// Playback speed options as `(multiplier, display_label)` pairs.
    pub speeds: Vec<(f32, String)>,
    /// Accessible label for the virtualized command step list.
    pub rows_list: String,
    /// Header label for the selected-row inspector panel.
    pub inspector_title: String,
    /// Section heading for the raw / pseudocode command source in the inspector.
    pub inspector_command: String,
    /// Section heading for the execution state and timing in the inspector.
    pub inspector_status: String,
    /// Section heading for watched variables in the inspector.
    pub inspector_watches: String,
    /// Section heading for side effects in the inspector.
    pub inspector_effects: String,
    /// Section heading for captured stdout/stderr output in the inspector.
    pub inspector_output: String,
    /// Display label for [`ShellState::Pending`].
    pub state_pending: String,
    /// Display label for [`ShellState::Running`].
    pub state_running: String,
    /// Display label for [`ShellState::Ok`].
    pub state_ok: String,
    /// Display label for [`ShellState::Fail`].
    pub state_fail: String,
    /// Display label for [`ShellState::Skipped`].
    pub state_skipped: String,
    /// Label for expanding a collapsed preview (`ShellViz::preview`).
    pub expand: String,
    /// Label for collapsing an expanded preview.
    pub collapse: String,
}

impl ShellVizLabels {
    fn state_label(&self, state: ShellState) -> &str {
        match state {
            ShellState::Pending => &self.state_pending,
            ShellState::Running => &self.state_running,
            ShellState::Ok => &self.state_ok,
            ShellState::Fail => &self.state_fail,
            ShellState::Skipped => &self.state_skipped,
        }
    }
}

/// Persistent interactive state for [`ShellViz`]: the [`ShellVizPresentation`], deterministic
/// [`PlaybackState`], timeline scrubber drag model, and preview expansion state.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellVizModel {
    presentation: Rc<ShellVizPresentation>,
    playback: PlaybackState,
    scrub: SliderModel,
    expanded: bool,
    resume_after_scrub: bool,
    generation: u64,
}

impl Default for ShellVizModel {
    fn default() -> Self {
        Self::new(ShellVizPresentation::default())
    }
}

impl ShellVizModel {
    /// Creates a model for `presentation`, paused at `0 ms`.
    #[must_use]
    pub fn new(presentation: ShellVizPresentation) -> Self {
        let dur = presentation.total_duration_ms;
        Self {
            presentation: Rc::new(presentation),
            playback: PlaybackState::new(dur),
            scrub: SliderModel::new(0.0),
            expanded: false,
            resume_after_scrub: false,
            generation: 0,
        }
    }

    /// Returns the active [`ShellVizPresentation`].
    #[must_use]
    pub fn presentation(&self) -> &ShellVizPresentation {
        &self.presentation
    }

    /// Replaces the presentation, updating playback duration and clamping playhead and selection.
    pub fn set_presentation(&mut self, presentation: ShellVizPresentation) {
        let dur = presentation.total_duration_ms;
        let row_count = presentation.rows.len();
        self.presentation = Rc::new(presentation);
        self.playback.duration_ms = dur;
        if self.playback.live {
            self.playback.position_ms = dur;
        } else {
            self.playback.position_ms = self.playback.position_ms.min(dur);
        }
        self.playback
            .select_row(self.playback.selected_row, row_count);
        self.scrub.set(self.playback.position_ms as f64);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Returns the current [`PlaybackState`].
    #[must_use]
    pub fn playback(&self) -> &PlaybackState {
        &self.playback
    }

    /// Returns a mutable reference to the underlying [`PlaybackState`].
    pub fn playback_mut(&mut self) -> &mut PlaybackState {
        &mut self.playback
    }

    /// Returns the active display mode (`Raw` or `Pseudo`).
    #[must_use]
    pub fn mode(&self) -> ShellVizMode {
        self.presentation.mode
    }

    /// Sets the display mode (`Raw` or `Pseudo`).
    pub fn set_mode(&mut self, mode: ShellVizMode) {
        Rc::make_mut(&mut self.presentation).mode = mode;
    }

    /// Toggles between [`ShellVizMode::Raw`] and [`ShellVizMode::Pseudo`].
    pub fn toggle_mode(&mut self) {
        let next = match self.presentation.mode {
            ShellVizMode::Raw => ShellVizMode::Pseudo,
            ShellVizMode::Pseudo => ShellVizMode::Raw,
        };
        self.set_mode(next);
    }

    /// Returns the active [`ShellVizLayers`] flags.
    #[must_use]
    pub fn layers(&self) -> ShellVizLayers {
        self.presentation.layers
    }

    /// Replaces the active [`ShellVizLayers`] flags.
    pub fn set_layers(&mut self, layers: ShellVizLayers) {
        Rc::make_mut(&mut self.presentation).layers = layers;
    }

    /// Toggles the `color` syntax highlighting layer.
    pub fn toggle_color(&mut self) {
        let p = Rc::make_mut(&mut self.presentation);
        p.layers.color = !p.layers.color;
    }

    /// Toggles the `inline` watch-pill metadata layer.
    pub fn toggle_inline(&mut self) {
        let p = Rc::make_mut(&mut self.presentation);
        p.layers.inline = !p.layers.inline;
    }

    /// Toggles the `idioms` recognition highlight layer.
    pub fn toggle_idioms(&mut self) {
        let p = Rc::make_mut(&mut self.presentation);
        p.layers.idioms = !p.layers.idioms;
    }

    /// Toggles the `effects` side-effect badges layer.
    pub fn toggle_effects(&mut self) {
        let p = Rc::make_mut(&mut self.presentation);
        p.layers.effects = !p.layers.effects;
    }

    /// Toggles the `unwrap` pipeline-unwrap indentation layer.
    pub fn toggle_unwrap(&mut self) {
        let p = Rc::make_mut(&mut self.presentation);
        p.layers.unwrap = !p.layers.unwrap;
    }

    /// Starts forward timeline playback.
    pub fn play(&mut self) {
        self.playback.play();
    }

    /// Pauses timeline playback.
    pub fn pause(&mut self) {
        self.playback.pause();
    }

    /// Toggles play/pause state.
    pub fn toggle_play(&mut self) {
        if self.playback.playing {
            self.playback.pause();
        } else {
            self.playback.play();
        }
    }

    /// Steps the selected row by `delta` (`+1` next, `-1` previous) and moves the playhead.
    pub fn step(&mut self, delta: isize) {
        self.playback.step(&self.presentation.rows, delta);
        self.scrub.set(self.playback.position_ms as f64);
    }

    /// Resets playback to `0 ms`, paused, clearing row selection.
    pub fn reset(&mut self) {
        self.playback.reset();
        self.scrub.set(0.0);
    }

    /// Enables or disables live-tail following.
    pub fn set_live(&mut self, live: bool) {
        self.playback.set_live(live);
        self.scrub.set(self.playback.position_ms as f64);
    }

    /// Sets playback speed multiplier, clamped by [`PlaybackState::set_speed`].
    pub fn set_speed(&mut self, speed: f32) {
        self.playback.set_speed(speed);
    }

    /// Seeks the playhead to `ms`, clamped to `0..=total_duration_ms`.
    pub fn seek(&mut self, ms: u64) {
        self.playback.seek(ms);
        self.scrub.set(self.playback.position_ms as f64);
    }

    /// Advances the playhead by `dt_ms` wall-clock milliseconds when playing.
    pub fn advance(&mut self, dt_ms: u64) {
        self.playback.advance(dt_ms);
        if !self.scrub.is_dragging() {
            self.scrub.set(self.playback.position_ms as f64);
        }
    }

    /// Selects a row index within `0..rows.len()`, or clears selection with `None`.
    pub fn select_row(&mut self, index: Option<usize>) {
        self.playback
            .select_row(index, self.presentation.rows.len());
    }

    /// Whether preview disclosure is currently expanded.
    #[must_use]
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Sets preview expansion state.
    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    /// Toggles preview expansion state.
    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }

    fn apply_scrub(&mut self, ev: SliderEvent) {
        match ev {
            SliderEvent::Begin => {
                self.resume_after_scrub = self.playback.playing;
                self.playback.pause();
                self.scrub.apply(ev);
            }
            SliderEvent::Drag(v) | SliderEvent::Step(v) => {
                self.scrub.apply(ev);
                let ms = if v.is_finite() && v >= 0.0 {
                    v.round() as u64
                } else {
                    0
                };
                self.playback.seek(ms);
            }
            SliderEvent::End => {
                self.scrub.apply(ev);
                if self.resume_after_scrub {
                    self.resume_after_scrub = false;
                    self.playback.play();
                }
            }
            SliderEvent::Cancel => {
                self.scrub.apply(ev);
                let ms = self.scrub.value().max(0.0).round() as u64;
                self.playback.seek(ms);
                if self.resume_after_scrub {
                    self.resume_after_scrub = false;
                    self.playback.play();
                }
            }
        }
    }
}

type ModelMut<S> = Rc<dyn Fn(&mut S) -> &mut ShellVizModel>;

/// Native GPU semantic shell execution viewer for [`ShellVizPresentation`].
pub struct ShellViz<S> {
    key: Key,
    labels: Rc<ShellVizLabels>,
    presentation: Rc<ShellVizPresentation>,
    playback: PlaybackState,
    scrub: SliderModel,
    expanded: bool,
    generation: u64,
    get_mut: ModelMut<S>,
    height: f32,
    preview_rows: Option<usize>,
    show_inspector: bool,
    show_transport: bool,
    on_select_row: Option<Handler<S, Option<usize>>>,
    on_mode_change: Option<Handler<S, ShellVizMode>>,
    on_layers_change: Option<Handler<S, ShellVizLayers>>,
}

impl<S: 'static> ShellViz<S> {
    /// Creates a [`ShellViz`] view bound to `model` and mutable accessor `get_mut`.
    pub fn new(
        key: impl Into<Key>,
        labels: ShellVizLabels,
        model: &ShellVizModel,
        get_mut: impl Fn(&mut S) -> &mut ShellVizModel + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            labels: Rc::new(labels),
            presentation: Rc::clone(&model.presentation),
            playback: model.playback.clone(),
            scrub: model.scrub.clone(),
            expanded: model.expanded,
            generation: model.generation,
            get_mut: Rc::new(get_mut),
            height: 280.0,
            preview_rows: None,
            show_inspector: true,
            show_transport: true,
            on_select_row: None,
            on_mode_change: None,
            on_layers_change: None,
        }
    }

    /// Sets the scrollable step-list height in logical px (default `280.0`, minimum `100.0`).
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.max(100.0);
        }
        self
    }

    /// Enables compact embed mode showing at most `rows` steps until expanded.
    pub fn preview(mut self, rows: usize) -> Self {
        self.preview_rows = Some(rows.max(1));
        self
    }

    /// Shows or hides the selected-row detail inspector panel (default `true`).
    pub fn show_inspector(mut self, show: bool) -> Self {
        self.show_inspector = show;
        self
    }

    /// Shows or hides the playback transport bar (default `true`).
    pub fn show_transport(mut self, show: bool) -> Self {
        self.show_transport = show;
        self
    }

    /// Registers a callback invoked whenever the selected row changes.
    pub fn on_select_row(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_select_row = Some(Rc::new(f));
        self
    }

    /// Registers a callback invoked when the user switches between `Raw` and `Pseudo` modes.
    pub fn on_mode_change(mut self, f: impl Fn(&mut S, &mut Act, ShellVizMode) + 'static) -> Self {
        self.on_mode_change = Some(Rc::new(f));
        self
    }

    /// Registers a callback invoked when any of the five annotation layer toggles changes.
    pub fn on_layers_change(
        mut self,
        f: impl Fn(&mut S, &mut Act, ShellVizLayers) + 'static,
    ) -> Self {
        self.on_layers_change = Some(Rc::new(f));
        self
    }

    /// Builds the semantic shell visualization element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let focused = cx.focus_within(&key_str);

        let total_rows = self.presentation.rows.len();
        let can_collapse = self.preview_rows.is_some_and(|n| total_rows > n);
        let collapsed = can_collapse && !self.expanded;
        let visible_count = match (self.preview_rows, collapsed) {
            (Some(n), true) => n.min(total_rows),
            _ => total_rows,
        };

        let header = self.build_header(cx, &key_str, collapsed);
        let rows_area = self.build_rows(cx, &key_str, visible_count, collapsed);

        let region_label = self
            .presentation
            .title
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.labels.title.clone());

        let mut root = col()
            .key(self.key.clone())
            .role(Role::Region)
            .label(region_label)
            .w_full()
            .fill(c.page)
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t))
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(rows_area);

        if self.show_transport && !collapsed {
            root = root
                .child(Divider::horizontal().build(cx))
                .child(self.build_transport(cx, &key_str));
        }

        if self.show_inspector
            && !collapsed
            && let Some(idx) = self.playback.selected_row
            && let Some(selected) = self.presentation.rows.get(idx)
        {
            root = root
                .child(Divider::horizontal().build(cx))
                .child(self.build_inspector(cx, &key_str, selected));
        }

        if can_collapse {
            let get_exp = Rc::clone(&self.get_mut);
            let lbl = if self.expanded {
                self.labels.collapse.clone()
            } else {
                self.labels.expand.clone()
            };
            let footer = row()
                .w_full()
                .min_h(30.0)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .justify(Justify::Center)
                .align(Align::Center)
                .fill(c.sunken)
                .child(
                    Button::new(format!("{key_str}:expand"), lbl)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .icon(if self.expanded {
                            Builtin::ChevronUp
                        } else {
                            Builtin::ChevronDown
                        })
                        .on_press(move |s, _| get_exp(s).toggle_expanded())
                        .build(cx),
                );
            root = root.child(Divider::horizontal().build(cx)).child(footer);
        }

        // Only schedule the playback clock while actively playing so paused views sleep at rest.
        if self.playback.playing {
            let get_tick = Rc::clone(&self.get_mut);
            root = root.on_visible_interval_with(1.0 / 30.0, move |s, a| {
                let dt_ms = (a.elapsed() * 1000.0).round() as u64;
                get_tick(s).advance(dt_ms.max(16));
            });
        }

        root
    }

    fn build_header(&self, cx: &Cx, key_str: &str, collapsed: bool) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let title_text = self
            .presentation
            .title
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.labels.title.clone());

        let mode_idx = match self.presentation.mode {
            ShellVizMode::Raw => 0,
            ShellVizMode::Pseudo => 1,
        };
        let get_mode = Rc::clone(&self.get_mut);
        let on_mode = self.on_mode_change.clone();
        let mode_switch = Segmented::new(
            format!("{key_str}:mode"),
            self.labels.mode_group.clone(),
            [
                Choice::new(self.labels.mode_raw.clone()),
                Choice::new(self.labels.mode_pseudo.clone()),
            ],
        )
        .size(ButtonSize::XSmall)
        .selected(Some(mode_idx))
        .on_select(move |s, a, idx| {
            let next = if idx == 0 {
                ShellVizMode::Raw
            } else {
                ShellVizMode::Pseudo
            };
            get_mode(s).set_mode(next);
            if let Some(cb) = &on_mode {
                cb(s, a, next);
            }
        })
        .build(cx);

        let title_row = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                icon(Builtin::SquareTerminal)
                    .size(13.0)
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0),
            )
            .child(
                text(title_text)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .max_lines(1)
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(mode_switch);

        let mut header = col()
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .gap(t.spacing.s2)
            .fill(c.sunken)
            .child(title_row);

        if !collapsed {
            type LayerToggle = fn(&mut ShellVizModel);
            let layers = self.presentation.layers;
            let specs: [(&str, &str, bool, LayerToggle); 5] = [
                (
                    "color",
                    &self.labels.layer_color,
                    layers.color,
                    ShellVizModel::toggle_color,
                ),
                (
                    "inline",
                    &self.labels.layer_inline,
                    layers.inline,
                    ShellVizModel::toggle_inline,
                ),
                (
                    "idioms",
                    &self.labels.layer_idioms,
                    layers.idioms,
                    ShellVizModel::toggle_idioms,
                ),
                (
                    "effects",
                    &self.labels.layer_effects,
                    layers.effects,
                    ShellVizModel::toggle_effects,
                ),
                (
                    "unwrap",
                    &self.labels.layer_unwrap,
                    layers.unwrap,
                    ShellVizModel::toggle_unwrap,
                ),
            ];
            let mut chips = wrap_row()
                .w_full()
                .role(Role::Group)
                .label(self.labels.layers_group.clone())
                .gap(6.0);
            for (slug, lbl, on, toggle_fn) in specs {
                let get_layer = Rc::clone(&self.get_mut);
                let on_layers = self.on_layers_change.clone();
                let chip = Button::new(format!("{key_str}:layer:{slug}"), lbl.to_string())
                    .variant(if on {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .size(ButtonSize::XSmall)
                    .selected(on)
                    .on_press(move |s, a| {
                        let m = get_layer(s);
                        toggle_fn(m);
                        let next = m.layers();
                        if let Some(cb) = &on_layers {
                            cb(s, a, next);
                        }
                    })
                    .build(cx);
                chips = chips.child(chip);
            }
            header = header.child(chips);
        }

        header
    }

    fn build_rows(&self, cx: &Cx, key_str: &str, count: usize, collapsed: bool) -> El<S> {
        let t = cx.theme();
        let row_h = (t.text.xs.line.ceil() + 14.0).max(32.0);
        let shared = Rc::new(ShellRowRenderer {
            presentation: Rc::clone(&self.presentation),
            labels: Rc::clone(&self.labels),
            now_ms: self.playback.position_ms,
            selected_row: self.playback.selected_row,
            active_row: self.presentation.active_row_at(self.playback.position_ms),
            reduced_motion: cx.reduced_motion(),
            get_mut: Rc::clone(&self.get_mut),
            on_select_row: self.on_select_row.clone(),
            row_h,
        });

        let build_shared = Rc::clone(&shared);
        let text_shared = Rc::clone(&shared);
        let row_key_prefix = format!("{key_str}:item");
        let list_view = list(
            format!("{key_str}:list:{}", self.generation),
            count,
            move |i| format!("{row_key_prefix}:{i}"),
            move |_: &S, cx: &Cx, i| build_shared.render_row(cx, i),
        )
        .role(Role::List)
        .label(self.labels.rows_list.clone())
        .estimate(move |_| row_h)
        .row_text(move |_: &S, i| text_shared.plain_row(i))
        .w_full();

        let area_h = if collapsed {
            (count as f32 * row_h + t.spacing.s2 * 2.0).max(row_h + t.spacing.s2 * 2.0)
        } else {
            self.height
        };

        col()
            .key(format!("{key_str}:scroll"))
            .w_full()
            .h(area_h)
            .min_h(0.0)
            .scroll_y()
            .pad_xy(t.spacing.s2, t.spacing.s2)
            .child(list_view)
    }

    fn build_transport(&self, cx: &Cx, key_str: &str) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let pb = &self.playback;
        let duration = pb.duration_ms;

        let get_play = Rc::clone(&self.get_mut);
        let play_btn = IconButton::new(
            format!("{key_str}:play"),
            if pb.playing {
                self.labels.pause.clone()
            } else {
                self.labels.play.clone()
            },
            if pb.playing {
                Builtin::Pause
            } else {
                Builtin::Play
            },
        )
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::Compact)
        .on_press(move |s, _| get_play(s).toggle_play())
        .build(cx);

        let get_back = Rc::clone(&self.get_mut);
        let on_sel_back = self.on_select_row.clone();
        let step_back_btn = IconButton::new(
            format!("{key_str}:step-back"),
            self.labels.step_back.clone(),
            Builtin::ChevronLeft,
        )
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Compact)
        .on_press(move |s, a| {
            let m = get_back(s);
            let prev = m.playback().selected_row;
            m.step(-1);
            let next = m.playback().selected_row;
            if next != prev
                && let Some(cb) = &on_sel_back
            {
                cb(s, a, next);
            }
        })
        .build(cx);

        let get_fwd = Rc::clone(&self.get_mut);
        let on_sel_fwd = self.on_select_row.clone();
        let step_fwd_btn = IconButton::new(
            format!("{key_str}:step-forward"),
            self.labels.step_forward.clone(),
            Builtin::ChevronRight,
        )
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Compact)
        .on_press(move |s, a| {
            let m = get_fwd(s);
            let prev = m.playback().selected_row;
            m.step(1);
            let next = m.playback().selected_row;
            if next != prev
                && let Some(cb) = &on_sel_fwd
            {
                cb(s, a, next);
            }
        })
        .build(cx);

        let get_reset = Rc::clone(&self.get_mut);
        let on_sel_reset = self.on_select_row.clone();
        let reset_btn = IconButton::new(
            format!("{key_str}:reset"),
            self.labels.reset.clone(),
            Builtin::RotateCcw,
        )
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Compact)
        .on_press(move |s, a| {
            let m = get_reset(s);
            let prev = m.playback().selected_row;
            m.reset();
            let next = m.playback().selected_row;
            if next != prev
                && let Some(cb) = &on_sel_reset
            {
                cb(s, a, next);
            }
        })
        .build(cx);

        let get_live = Rc::clone(&self.get_mut);
        let live_on = pb.live;
        let live_btn = Button::new(format!("{key_str}:live"), self.labels.live.clone())
            .variant(if live_on {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Outline
            })
            .size(ButtonSize::XSmall)
            .selected(live_on)
            .on_press(move |s, _| get_live(s).set_live(!live_on))
            .build(cx);

        let controls = row()
            .align(Align::Center)
            .gap(4.0)
            .shrink(0.0)
            .child(play_btn)
            .child(step_back_btn)
            .child(step_fwd_btn)
            .child(reset_btn)
            .child(live_btn);

        let pos = if self.scrub.is_dragging() {
            self.scrub.value()
        } else {
            pb.position_ms as f64
        };
        let step = ((duration as f64) / 40.0).clamp(10.0, 250.0);
        let time_text = format!("{} / {}", fmt_ms(pb.position_ms), fmt_ms(duration));
        let get_scrub = Rc::clone(&self.get_mut);
        let scrubber = Slider::new(format!("{key_str}:scrubber"), self.labels.scrubber.clone())
            .range(0.0, duration.max(1) as f64)
            .step(step)
            .value(pos.clamp(0.0, duration.max(1) as f64))
            .dragging(self.scrub.is_dragging())
            .value_text(time_text.clone())
            .disabled(duration == 0)
            .on_event(move |s, _, ev| get_scrub(s).apply_scrub(ev))
            .build(cx)
            .grow(1.0)
            .min_w(120.0);

        let scrub_row = row()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .grow(1.0)
            .min_w(180.0)
            .child(scrubber)
            .child(
                text(time_text)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0),
            );

        let mut bar = wrap_row()
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(c.sunken)
            .child(controls)
            .child(scrub_row);

        if !self.labels.speeds.is_empty() {
            let mut speeds = row()
                .role(Role::Group)
                .label(self.labels.speed_group.clone())
                .align(Align::Center)
                .gap(4.0)
                .shrink(0.0);
            for (idx, (mult, lbl)) in self.labels.speeds.iter().enumerate() {
                let mult = *mult;
                let active = (pb.speed - mult).abs() < 0.01;
                let get_spd = Rc::clone(&self.get_mut);
                let btn = Button::new(format!("{key_str}:speed:{idx}"), lbl.clone())
                    .variant(if active {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .size(ButtonSize::XSmall)
                    .selected(active)
                    .on_press(move |s, _| get_spd(s).set_speed(mult))
                    .build(cx);
                speeds = speeds.child(btn);
            }
            bar = bar.child(speeds);
        }

        bar
    }

    fn build_inspector(&self, cx: &Cx, key_str: &str, row_data: &ShellVizRow) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let state = ShellVizPresentation::row_state_at(row_data, self.playback.position_ms);
        let tone = state_tone(state);
        let state_lbl = self.labels.state_label(state);
        let status_tag_text = match row_data.exit_code {
            Some(code) if matches!(state, ShellState::Ok | ShellState::Fail) => {
                format!("{state_lbl} · {code}")
            }
            _ => state_lbl.to_string(),
        };

        let mut head = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                text(self.labels.inspector_title.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                text(row_data.id.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            )
            .child(el().grow(1.0));
        if !self.labels.inspector_status.is_empty() {
            head = head.child(
                text(self.labels.inspector_status.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .shrink(0.0),
            );
        }
        head = head.child(
            Tag::new(status_tag_text)
                .tone(tone)
                .size(TagSize::Small)
                .build(cx),
        );
        if let Some(dur) = row_data.duration_ms() {
            head = head.child(
                text(fmt_ms(dur))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0),
            );
        }

        let mut panel = col()
            .key(format!("{key_str}:inspector"))
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .gap(t.spacing.s2)
            .fill(c.sunken.with_alpha(0.55))
            .child(head);

        let mut cmd_block = col()
            .w_full()
            .gap(3.0)
            .child(
                text(self.labels.inspector_command.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted),
            )
            .child(
                text(row_data.raw.clone())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_strong),
            );
        if !row_data.pseudo.is_empty() && row_data.pseudo != row_data.raw {
            cmd_block = cmd_block.child(
                text(row_data.pseudo.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }
        panel = panel.child(cmd_block);

        if !row_data.watches.is_empty() {
            let mut pills = wrap_row().w_full().gap(6.0);
            for w in &row_data.watches {
                pills = pills.child(render_watch_pill(cx, w));
            }
            panel = panel.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(self.labels.inspector_watches.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    )
                    .child(pills),
            );
        }

        if !row_data.effects.is_empty() {
            let mut effs = wrap_row().w_full().gap(6.0);
            for eff in &row_data.effects {
                effs = effs.child(render_effect_badge(cx, eff));
            }
            panel = panel.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(self.labels.inspector_effects.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    )
                    .child(effs),
            );
        }

        if let Some(out) = &row_data.output
            && !out.is_empty()
        {
            panel = panel.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(self.labels.inspector_output.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    )
                    .child(
                        col()
                            .w_full()
                            .pad_xy(t.spacing.s2, t.spacing.s1)
                            .radius(t.radii.small)
                            .fill(c.page)
                            .border(1.0, c.line)
                            .child(
                                text(out.clone())
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_body),
                            ),
                    ),
            );
        }

        panel
    }
}

struct ShellRowRenderer<S> {
    presentation: Rc<ShellVizPresentation>,
    labels: Rc<ShellVizLabels>,
    now_ms: u64,
    selected_row: Option<usize>,
    active_row: Option<usize>,
    reduced_motion: bool,
    get_mut: ModelMut<S>,
    on_select_row: Option<Handler<S, Option<usize>>>,
    row_h: f32,
}

impl<S: 'static> ShellRowRenderer<S> {
    fn plain_row(&self, idx: usize) -> String {
        let Some(r) = self.presentation.rows.get(idx) else {
            return String::new();
        };
        match self.presentation.mode {
            ShellVizMode::Raw => r.raw.clone(),
            ShellVizMode::Pseudo => r.pseudo.clone(),
        }
    }

    fn render_row(&self, cx: &Cx, idx: usize) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let Some(row_data) = self.presentation.rows.get(idx) else {
            return el().h(self.row_h);
        };

        let layers = self.presentation.layers;
        let state = ShellVizPresentation::row_state_at(row_data, self.now_ms);
        let is_selected = self.selected_row == Some(idx);
        let is_playhead = self.active_row == Some(idx) && state == ShellState::Running;

        // 500 ms completion trail highlight; disabled under reduced motion while keeping static marks.
        let trail_alpha = if self.reduced_motion {
            0.0
        } else if matches!(state, ShellState::Ok | ShellState::Fail)
            && let Some(done_ms) = row_data.completed_ms
        {
            PlaybackState::trail_alpha(done_ms, self.now_ms)
        } else {
            0.0
        };

        let base_fill = if is_selected {
            selected_fill(t)
        } else if is_playhead {
            tone_tint(t, Tone::Accent)
        } else if trail_alpha > 0.0 {
            let strength = if t.scheme.is_dark() { 0.24 } else { 0.16 };
            tone_color(t, state_tone(state)).with_alpha(trail_alpha * strength)
        } else {
            Color::TRANSPARENT
        };

        let hover_bg = if is_selected {
            hover_selected(t)
        } else {
            hover(t)
        };

        let indent_level = compute_indent_level(row_data, layers.unwrap);
        let (mark_glyph, mark_color) = state_mark(t, state);

        let mut gutter = row()
            .align(Align::Center)
            .gap(6.0)
            .shrink(0.0)
            .child(
                text(format!("{:>2}", row_data.index + 1))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .w(18.0)
                    .shrink(0.0),
            )
            .child(
                icon(mark_glyph)
                    .size(13.0)
                    .color(mark_color)
                    .el()
                    .shrink(0.0),
            );

        if indent_level > 0 {
            let mut guides = row().align(Align::Center).gap(12.0).shrink(0.0);
            for _ in 0..indent_level {
                guides = guides.child(el().w(1.0).h(16.0).fill(c.line));
            }
            gutter = gutter.child(guides);
        }

        let source_el = render_row_source(t, row_data, self.presentation.mode, layers, c.page);

        let mut content = wrap_row()
            .align(Align::Center)
            .gap(6.0)
            .grow(1.0)
            .min_w(0.0)
            .child(source_el);

        if layers.inline
            && !row_data.watches.is_empty()
            && !matches!(state, ShellState::Pending | ShellState::Skipped)
        {
            for watch in &row_data.watches {
                content = content.child(render_watch_pill(cx, watch));
            }
        }

        if layers.effects && !row_data.effects.is_empty() {
            for eff in &row_data.effects {
                content = content.child(render_effect_badge(cx, eff));
            }
        }

        let state_lbl = self.labels.state_label(state);
        let get_sel = Rc::clone(&self.get_mut);
        let on_sel = self.on_select_row.clone();

        let accent_bar = el()
            .w(2.5)
            .h(18.0)
            .radius(t.radii.pill)
            .fill(if is_selected || is_playhead {
                c.accent
            } else if trail_alpha > 0.0 {
                tone_color(t, state_tone(state)).with_alpha(trail_alpha)
            } else {
                Color::TRANSPARENT
            })
            .shrink(0.0);

        row()
            .role(Role::ListItem)
            .label(format!("{} {}", row_data.id, state_lbl))
            .selected(is_selected)
            .w_full()
            .min_h(self.row_h)
            .pad_xy(6.0, 4.0)
            .gap(8.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .fill(base_fill)
            .hover_fill(hover_bg)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| {
                get_sel(s).select_row(Some(idx));
                if let Some(cb) = &on_sel {
                    cb(s, a, Some(idx));
                }
            })
            .child(accent_bar)
            .child(gutter)
            .child(content)
    }
}

/// Computes visual AST indentation level for `row_data` based on leading whitespace and pipeline
/// unwrap continuations.
#[must_use]
pub fn compute_indent_level(row_data: &ShellVizRow, unwrap: bool) -> usize {
    let leading_spaces = row_data
        .raw
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum::<usize>();
    let base = leading_spaces / 2;
    let trimmed = row_data.raw.trim_start();
    let continuation = if unwrap
        && (trimmed.starts_with('|')
            || trimmed.starts_with("&&")
            || trimmed.starts_with("||")
            || trimmed.starts_with(';'))
    {
        1
    } else {
        0
    };
    (base + continuation).min(6)
}

fn render_row_source<S>(
    t: &Theme,
    row_data: &ShellVizRow,
    mode: ShellVizMode,
    layers: ShellVizLayers,
    surface: Color,
) -> El<S> {
    let c = &t.colors;
    match mode {
        ShellVizMode::Pseudo => {
            let body = if row_data.pseudo.is_empty() {
                row_data.raw.trim().to_string()
            } else {
                row_data.pseudo.trim().to_string()
            };
            text(body)
                .font_size(t.text.xs.size)
                .color(if layers.color {
                    c.text_strong
                } else {
                    c.text_body
                })
                .shrink(1.0)
        }
        ShellVizMode::Raw => {
            if row_data.segments.is_empty() {
                return text(row_data.raw.trim().to_string())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_strong)
                    .shrink(1.0);
            }
            let spans: Vec<Span> = row_data
                .segments
                .iter()
                .map(|seg| segment_to_span(seg, layers, t, surface))
                .collect();
            rich(spans)
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_strong)
                .shrink(1.0)
        }
    }
}

fn segment_to_span(
    seg: &ShellVizSegment,
    layers: ShellVizLayers,
    t: &Theme,
    surface: Color,
) -> Span {
    let c = &t.colors;
    let mut sp = span(seg.text.clone()).mono();

    let ink = if layers.color {
        let raw = seg
            .color
            .as_deref()
            .and_then(parse_hex_color)
            .unwrap_or_else(|| token_kind_color(&seg.kind, t));
        ensure_token_contrast(raw, surface, c.text_strong)
    } else {
        c.text_strong
    };
    sp = sp.color(ink);

    if seg.kind == "cmd" {
        sp = sp.weight(t.text.weight.semibold);
    } else if seg.kind == "comment" {
        sp = sp.italic();
    }

    if layers.idioms && (seg.kind == "idiom" || seg.tooltip.is_some()) {
        sp = sp
            .background(tone_tint(t, Tone::Accent))
            .underline_with(Line::dotted().color(c.accent));
    }

    sp
}

fn token_kind_color(kind: &str, t: &Theme) -> Color {
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    match kind {
        "cmd" => c.accent,
        "flag" => {
            if dark {
                Color::hex(0x67E8F9)
            } else {
                Color::hex(0x0E7490)
            }
        }
        "pipe" | "operator" | "redirect" => tone_ink(t, Tone::Warning),
        "path" | "string" => tone_ink(t, Tone::Success),
        "var" | "idiom" => {
            if dark {
                Color::hex(0xE879F9)
            } else {
                Color::hex(0xA21CAF)
            }
        }
        "comment" => c.text_muted,
        _ => c.text_strong,
    }
}

fn parse_hex_color(raw: &str) -> Option<Color> {
    let hex = raw.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let val = u32::from_str_radix(hex, 16).ok()?;
    Some(Color::hex(val))
}

fn ensure_token_contrast(fg: Color, bg: Color, fallback: Color) -> Color {
    let fg = fg.with_alpha(1.0);
    let bg = bg.with_alpha(1.0);
    if fg.contrast(bg) >= MIN_TOKEN_CONTRAST {
        return fg;
    }
    let target = if fallback.contrast(bg) >= MIN_TOKEN_CONTRAST {
        fallback.with_alpha(1.0)
    } else if Color::WHITE.contrast(bg) >= Color::BLACK.contrast(bg) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    for step in 1..=20 {
        let candidate = fg.mix(target, step as f32 / 20.0);
        if candidate.contrast(bg) >= MIN_TOKEN_CONTRAST {
            return candidate;
        }
    }
    target
}

fn render_watch_pill<S>(cx: &Cx, w: &ShellVizWatch) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let bg = if w.changed {
        tone_tint(t, Tone::Accent)
    } else {
        c.sunken
    };
    let ink = if w.changed {
        tone_ink(t, Tone::Accent)
    } else {
        c.text_muted
    };
    let border = if w.changed {
        c.accent.with_alpha(0.45)
    } else {
        c.line
    };
    row()
        .pad_xy(6.0, 2.0)
        .radius(t.radii.pill)
        .fill(bg)
        .border(1.0, border)
        .shrink(0.0)
        .child(
            text(format!("‹ {} = {} ›", w.name, w.value))
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(ink),
        )
}

fn render_effect_badge<S>(cx: &Cx, eff: &ShellVizEffect) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let (glyph, tone) = effect_glyph_and_tone(&eff.kind);
    let tip = eff
        .detail
        .clone()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| format!("{} · {}", eff.kind, eff.target));
    row()
        .align(Align::Center)
        .gap(4.0)
        .pad_xy(6.0, 2.0)
        .radius(t.radii.small)
        .fill(tone_tint(t, tone))
        .border(1.0, tone_color(t, tone).with_alpha(0.35))
        .tooltip(tip)
        .shrink(0.0)
        .child(
            icon(glyph)
                .size(11.0)
                .color(tone_ink(t, tone))
                .el()
                .shrink(0.0),
        )
        .child(
            text(eff.target.clone())
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_strong),
        )
}

fn effect_glyph_and_tone(kind: &str) -> (Builtin, Tone) {
    if kind.starts_with("fs_delete") || kind.starts_with("rm") {
        (Builtin::Trash, Tone::Danger)
    } else if kind.starts_with("fs") {
        (Builtin::File, Tone::Warning)
    } else if kind.starts_with("net") {
        (Builtin::Globe, Tone::Accent)
    } else if kind.starts_with("env") {
        (Builtin::Sliders, Tone::Accent)
    } else if kind.starts_with("db") {
        (Builtin::Database, Tone::Warning)
    } else if kind.starts_with("proc") || kind.starts_with("exec") {
        (Builtin::SquareTerminal, Tone::Neutral)
    } else {
        (Builtin::Zap, Tone::Warning)
    }
}

fn state_tone(state: ShellState) -> Tone {
    match state {
        ShellState::Pending | ShellState::Skipped => Tone::Neutral,
        ShellState::Running => Tone::Accent,
        ShellState::Ok => Tone::Success,
        ShellState::Fail => Tone::Danger,
    }
}

fn state_mark(t: &Theme, state: ShellState) -> (Builtin, Color) {
    let c = &t.colors;
    match state {
        ShellState::Pending => (Builtin::Circle, c.text_muted),
        ShellState::Running => (Builtin::Play, c.accent),
        ShellState::Ok => (Builtin::CircleCheck, tone_ink(t, Tone::Success)),
        ShellState::Fail => (Builtin::CircleX, tone_ink(t, Tone::Danger)),
        ShellState::Skipped => (Builtin::Minus, c.text_muted),
    }
}

/// Formats milliseconds as `M:SS.d` with no locale-specific alphabetic suffixes.
fn fmt_ms(ms: u64) -> String {
    let mins = ms / 60_000;
    let secs = (ms / 1_000) % 60;
    let tenths = (ms / 100) % 10;
    format!("{mins}:{secs:02}.{tenths}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_presentation() -> ShellVizPresentation {
        ShellVizPresentation {
            title: Some("deploy.sh".into()),
            mode: ShellVizMode::Raw,
            layers: ShellVizLayers::default(),
            rows: vec![
                ShellVizRow {
                    id: "step-1".into(),
                    index: 0,
                    raw: "cargo test --locked".into(),
                    pseudo: "Run locked test suite".into(),
                    segments: vec![
                        ShellVizSegment {
                            text: "cargo".into(),
                            kind: "cmd".into(),
                            color: None,
                            tooltip: None,
                        },
                        ShellVizSegment {
                            text: " test --locked".into(),
                            kind: "flag".into(),
                            color: None,
                            tooltip: None,
                        },
                    ],
                    state: ShellState::Ok,
                    exit_code: Some(0),
                    started_ms: Some(0),
                    completed_ms: Some(400),
                    effects: vec![],
                    watches: vec![ShellVizWatch {
                        name: "TESTS".into(),
                        value: "42".into(),
                        changed: true,
                    }],
                    output: Some("test result: ok.".into()),
                },
                ShellVizRow {
                    id: "step-2".into(),
                    index: 1,
                    raw: "  | tee build.log".into(),
                    pseudo: "Mirror output to build.log".into(),
                    segments: vec![],
                    state: ShellState::Fail,
                    exit_code: Some(1),
                    started_ms: Some(400),
                    completed_ms: Some(900),
                    effects: vec![ShellVizEffect {
                        kind: "fs_write".into(),
                        target: "build.log".into(),
                        detail: Some("Appends build output".into()),
                    }],
                    watches: vec![],
                    output: None,
                },
            ],
            total_duration_ms: 900,
        }
    }

    #[test]
    fn model_playback_toggles_and_stepping() {
        let mut model = ShellVizModel::new(sample_presentation());
        assert_eq!(model.mode(), ShellVizMode::Raw);
        model.toggle_mode();
        assert_eq!(model.mode(), ShellVizMode::Pseudo);

        assert!(model.layers().color);
        model.toggle_color();
        assert!(!model.layers().color);

        model.step(1);
        assert_eq!(model.playback().selected_row, Some(0));
        assert_eq!(model.playback().position_ms, 400);

        model.step(1);
        assert_eq!(model.playback().selected_row, Some(1));
        assert_eq!(model.playback().position_ms, 900);

        model.reset();
        assert_eq!(model.playback().selected_row, None);
        assert_eq!(model.playback().position_ms, 0);
    }

    #[test]
    fn indent_and_token_contrast_hold_in_light_and_dark() {
        let pres = sample_presentation();
        assert_eq!(compute_indent_level(&pres.rows[0], false), 0);
        assert_eq!(compute_indent_level(&pres.rows[1], false), 1);
        assert_eq!(compute_indent_level(&pres.rows[1], true), 2);

        for theme in [Theme::light(), Theme::dark()] {
            let bg = theme.colors.page;
            for kind in [
                "cmd", "flag", "pipe", "path", "var", "idiom", "comment", "plain",
            ] {
                let col = ensure_token_contrast(
                    token_kind_color(kind, &theme),
                    bg,
                    theme.colors.text_strong,
                );
                assert!(
                    col.contrast(bg) >= MIN_TOKEN_CONTRAST,
                    "scheme={:?} kind={kind}: contrast {:.2} < {MIN_TOKEN_CONTRAST}",
                    theme.scheme,
                    col.contrast(bg)
                );
            }
        }
    }
}
