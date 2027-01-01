//! Roadmap / project schedule [`GanttChart`]:
//! task list column, vertical bucket gridlines, time-bucket ruler header with aligned "Today"
//! pill, proportional schedule bars with completion fill & percentage badge, and milestone
//! diamonds.

use std::rc::Rc;

use weft::{
    Act, Align, Color, Cursor, Cx, DragPhase, El, Family, Key, Path, Point, Rect, Role, col, el,
    path, row, text,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Handler, RowLight, held, pressable, quick, row_ink, row_weight, scaled, tone_color, tone_tint,
};

/// Snaps `value` to `step` increments inside `[min, max]`.
pub fn snap_gantt_unit(value: f32, step: f32, min: f32, max: f32) -> f32 {
    if !value.is_finite() {
        return min;
    }
    let s = if step.is_finite() && step > 0.0 {
        step
    } else {
        0.25
    };
    ((value / s).round() * s).clamp(min, max)
}

type GanttRangeHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, f32, f32)>;
type GanttProgressHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, f32)>;

/// One scheduled task bar (or release milestone diamond) inside a [`GanttChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct GanttTask {
    /// Stable task identifier.
    pub id: String,
    /// Task name.
    pub name: String,
    /// Optional short owner/team tag shown subtly beside the task name.
    pub owner: Option<String>,
    /// Start position in units of `0.0..=total_units`.
    pub start: f32,
    /// End position in units (`> start`).
    pub end: f32,
    /// Completion ratio (`0.0..=1.0`).
    pub progress: f32,
    /// Renders a rotated diamond milestone marker at `start` when `true`.
    pub milestone: bool,
    /// Semantic bar color tone.
    pub tone: Tone,
    /// Predecessor task IDs that draw dependency connectors into this task's start.
    pub depends_on: Vec<String>,
}

impl GanttTask {
    /// Creates a scheduled task bar.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        start: f32,
        end: f32,
        progress: f32,
    ) -> GanttTask {
        let s = start.max(0.0);
        let e = end.max(s + 0.1);
        GanttTask {
            id: id.into(),
            name: name.into(),
            owner: None,
            start: s,
            end: e,
            progress: progress.clamp(0.0, 1.0),
            milestone: false,
            tone: Tone::Accent,
            depends_on: Vec::new(),
        }
    }

    /// Creates a point-in-time milestone diamond at `at`.
    pub fn milestone(id: impl Into<String>, name: impl Into<String>, at: f32) -> GanttTask {
        let s = at.max(0.0);
        GanttTask {
            id: id.into(),
            name: name.into(),
            owner: None,
            start: s,
            end: s + 0.1,
            progress: 1.0,
            milestone: true,
            tone: Tone::Accent,
            depends_on: Vec::new(),
        }
    }

    /// Sets an optional short owner/team tag.
    pub fn owner(mut self, words: impl Into<String>) -> Self {
        self.owner = Some(words.into());
        self
    }

    /// Sets the semantic color tone for this task bar.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds a dependency on predecessor task `id`, drawn as a connector arrow.
    pub fn depends_on(mut self, id: impl Into<String>) -> Self {
        self.depends_on.push(id.into());
        self
    }
}

/// Interactive horizontal project timeline / Gantt chart with direct bar dragging, edge resizing,
/// progress scrubbing, dependency connectors, and optional horizontal zoom/scrolling.
pub struct GanttChart<S> {
    key: Key,
    buckets: Vec<String>,
    tasks: Vec<GanttTask>,
    today_at: Option<f32>,
    selected: Option<String>,
    label_width: f32,
    bucket_width: Option<f32>,
    snap: f32,
    header_label: Option<String>,
    aria_label: Option<String>,
    on_select: Option<Handler<S, String>>,
    on_move: Option<GanttRangeHandler<S>>,
    on_resize: Option<GanttRangeHandler<S>>,
    on_progress: Option<GanttProgressHandler<S>>,
}

impl<S: 'static> GanttChart<S> {
    /// Creates a Gantt chart spanning `buckets` (e.g. `["W1", "W2", "W3", "W4"]`) with `tasks`.
    pub fn new(
        key: impl Into<Key>,
        buckets: impl IntoIterator<Item = impl Into<String>>,
        tasks: impl IntoIterator<Item = GanttTask>,
    ) -> GanttChart<S> {
        GanttChart {
            key: key.into(),
            buckets: buckets.into_iter().map(Into::into).collect(),
            tasks: tasks.into_iter().collect(),
            today_at: None,
            selected: None,
            label_width: 152.0,
            bucket_width: None,
            snap: 0.25,
            header_label: None,
            aria_label: None,
            on_select: None,
            on_move: None,
            on_resize: None,
            on_progress: None,
        }
    }

    /// Sets the width of the task label column in px (default `152.0`).
    pub fn label_width(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.label_width = px.clamp(80.0, 360.0);
        }
        self
    }

    /// Sets a fixed pixel width per bucket and enables horizontal scrolling when zoomed in.
    pub fn bucket_width(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.bucket_width = Some(px.clamp(48.0, 320.0));
        }
        self
    }

    /// Sets the drag/resize snapping increment in bucket units (default `0.25`).
    pub fn snap(mut self, step: f32) -> Self {
        if step.is_finite() && step > 0.0 {
            self.snap = step.clamp(0.05, 1.0);
        }
        self
    }

    /// Overrides the label column header text (localized by caller).
    pub fn header_label(mut self, words: impl Into<String>) -> Self {
        self.header_label = Some(words.into());
        self
    }

    /// Overrides the accessible region label (localized by caller).
    pub fn aria_label(mut self, words: impl Into<String>) -> Self {
        self.aria_label = Some(words.into());
        self
    }

    /// Draws a vertical "today" marker line and header pill at `unit` (in `0.0..=buckets.len()`).
    pub fn today(mut self, unit: f32) -> Self {
        self.today_at = Some(unit);
        self
    }

    /// Highlights the selected task ID.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Called with the clicked task ID.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with `(id, new_start, new_end)` when a task bar or milestone is dragged horizontally.
    pub fn on_move(mut self, f: impl Fn(&mut S, &mut Act, String, f32, f32) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Called with `(id, new_start, new_end)` when a task bar's start or end edge is resized.
    pub fn on_resize(mut self, f: impl Fn(&mut S, &mut Act, String, f32, f32) + 'static) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }

    /// Called with `(id, new_progress)` (`0.0..=1.0`) when a task's progress handle is scrubbed.
    pub fn on_progress(mut self, f: impl Fn(&mut S, &mut Act, String, f32) + 'static) -> Self {
        self.on_progress = Some(Rc::new(f));
        self
    }

    /// Builds the Gantt chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let bucket_count = self.buckets.len().max(1);
        let total = bucket_count as f32;

        let mut bucket_row = row().w(0.0).grow(1.0).h_full().align(Align::Center);
        for b in &self.buckets {
            bucket_row = bucket_row.child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .h_full()
                    .align(Align::Center)
                    .child(el().w(1.0).h_full().fill(c.line.with_alpha(0.6)))
                    .child(
                        text(b.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted)
                            .margin_xy(6.0, 0.0),
                    ),
            );
        }

        if let Some(today) = self.today_at {
            let tf = (today / total).clamp(0.02, 0.98);
            bucket_row = bucket_row.child(
                row()
                    .absolute()
                    .left(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .h(8.0)
                    .align(Align::End)
                    .a11y_hidden(true)
                    .child(el().w(0.0).grow(tf))
                    .child(el().size(6.0, 6.0).radius(3.0).fill(c.danger))
                    .child(el().w(0.0).grow((1.0 - tf).max(0.0))),
            );
        }

        let header_title = self.header_label.unwrap_or_else(|| "Milestone".to_string());
        let region_label = self
            .aria_label
            .unwrap_or_else(|| "Project roadmap".to_string());
        let row_h = scaled(t, 36.0);
        let snap_step = self.snap;
        let track_fixed_w = self.bucket_width.map(|bw| bw * total);
        let scroll_key = format!("{key_str}:scroll");
        let beside_track = self.label_width + 8.0 + t.spacing.s3 * 2.0;
        // Nothing is dragged before the first layout, which says how wide the chart is.
        let track_w = track_fixed_w.unwrap_or_else(|| {
            let view_w = cx.horizontal_viewport(&scroll_key).map_or(0.0, |v| v.1);
            (view_w - beside_track).max(1.0)
        });

        let header = row()
            .w_full()
            .h(scaled(t, 30.0))
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                text(header_title)
                    .w(self.label_width)
                    .shrink(0.0)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            )
            .child(if let Some(tw) = track_fixed_w {
                bucket_row.w(tw).shrink(0.0).grow(0.0)
            } else {
                bucket_row
            });

        // Precompute task positions so we can draw orthogonal dependency connectors cleanly.
        let task_positions: Vec<(String, usize, f32, f32)> = self
            .tasks
            .iter()
            .enumerate()
            .map(|(idx, tk)| (tk.id.clone(), idx, tk.start, tk.end))
            .collect();
        let has_deps = self.tasks.iter().any(|tk| !tk.depends_on.is_empty());
        let task_count = self.tasks.len();

        let mut rows_col = col().w_full().hover_group();
        for (i, task) in self.tasks.iter().enumerate() {
            if i > 0 {
                rows_col = rows_col.child(el().w_full().h(1.0).fill(c.line.with_alpha(0.55)));
            }
            let is_sel = self.selected.as_deref() == Some(task.id.as_str());
            let bar_col = tone_color(t, task.tone);
            let bar_bg = tone_tint(t, task.tone);

            // Subtle vertical column gridlines behind each row's timeline
            let mut vgrid = row()
                .absolute()
                .left(0.0)
                .right(0.0)
                .top(0.0)
                .bottom(0.0)
                .a11y_hidden(true);
            for _ in 0..bucket_count {
                vgrid = vgrid.child(
                    row()
                        .w(0.0)
                        .grow(1.0)
                        .h_full()
                        .child(el().w(1.0).h_full().fill(c.line.with_alpha(0.35))),
                );
            }

            let mut track = if let Some(tw) = track_fixed_w {
                row().w(tw).shrink(0.0)
            } else {
                row().w(0.0).grow(1.0)
            }
            .h_full()
            .align(Align::Center)
            .child(vgrid);

            if let Some(today) = self.today_at {
                let tf = (today / total).clamp(0.0, 1.0);
                track = track.child(
                    row()
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .a11y_hidden(true)
                        .child(el().w(0.0).grow(tf))
                        .child(el().w(1.5).h_full().fill(c.danger.with_alpha(0.75)))
                        .child(el().w(0.0).grow((1.0 - tf).max(0.0))),
                );
            }

            let tip = match &task.owner {
                Some(owner) => format!("{} · {:.0}% · {owner}", task.name, task.progress * 100.0),
                None => format!("{} · {:.0}%", task.name, task.progress * 100.0),
            };

            if task.milestone {
                let mf = (task.start / total).clamp(0.02, 0.96);
                let mut diamond = el()
                    .key(format!("{key_str}:bar:{}", task.id))
                    .size(11.0, 11.0)
                    .shrink(0.0)
                    .radius(2.0)
                    .fill(bar_col)
                    .rotate(45.0)
                    .tooltip(tip);
                if let Some(mv) = &self.on_move {
                    let mv = Rc::clone(mv);
                    let id = task.id.clone();
                    let orig_start = task.start;
                    diamond = diamond
                        .cursor(Cursor::Grab)
                        .on_drag_from_press(move |s, a, drag| {
                            if !matches!(drag.phase, DragPhase::Move | DragPhase::End) {
                                return;
                            }
                            let du = (drag.dx / track_w) * total;
                            let next = snap_gantt_unit(orig_start + du, snap_step, 0.0, total);
                            mv(s, a, id.clone(), next, (next + 0.1).min(total));
                        });
                }
                track = track
                    .child(el().w(0.0).grow(mf))
                    .child(diamond)
                    .child(el().w(0.0).grow((1.0 - mf).max(0.0)));
            } else {
                let s_frac = (task.start / total).clamp(0.0, 0.96);
                let w_frac = ((task.end - task.start) / total).clamp(0.04, 1.0 - s_frac);
                let t_frac = (1.0 - s_frac - w_frac).max(0.0);
                let pct_txt = format!("{:.0}%", task.progress * 100.0);
                let lin = |ch: f32| {
                    if ch <= 0.04045 {
                        ch / 12.92
                    } else {
                        ((ch + 0.055) / 1.055).powf(2.4)
                    }
                };
                let bar_lum =
                    0.2126 * lin(bar_col.r) + 0.7152 * lin(bar_col.g) + 0.0722 * lin(bar_col.b);
                let on_bar = if task.tone == Tone::Accent {
                    c.on_accent
                } else if bar_lum > 0.22 {
                    Color::rgba8(9, 9, 11, 255)
                } else {
                    Color::WHITE
                };
                let mut bar = row()
                    .key(format!("{key_str}:bar:{}", task.id))
                    .w(0.0)
                    .grow(w_frac)
                    .h(scaled(t, 20.0))
                    .radius(5.0)
                    .fill(bar_bg)
                    .border(1.0, bar_col.with_alpha(0.35))
                    .clip()
                    .align(Align::Center)
                    .tooltip(tip)
                    .child(
                        el().w(0.0)
                            .grow(task.progress.max(0.02))
                            .h_full()
                            .fill(bar_col),
                    )
                    .child(el().w(0.0).grow((1.0 - task.progress).max(0.0)))
                    .child(
                        row()
                            .absolute()
                            .left(6.0)
                            .top(0.0)
                            .bottom(0.0)
                            .align(Align::Center)
                            .ignore_pointer()
                            .child(
                                text(pct_txt)
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(if task.progress >= 0.35 {
                                        on_bar
                                    } else {
                                        c.text_strong
                                    }),
                            ),
                    );
                if let Some(mv) = &self.on_move {
                    let mv = Rc::clone(mv);
                    let id = task.id.clone();
                    let orig_s = task.start;
                    let dur = (task.end - task.start).max(snap_step);
                    bar = bar
                        .cursor(Cursor::Grab)
                        .on_drag_from_press(move |s, a, drag| {
                            if !matches!(drag.phase, DragPhase::Move | DragPhase::End) {
                                return;
                            }
                            let du = (drag.dx / track_w) * total;
                            let ns = snap_gantt_unit(
                                orig_s + du,
                                snap_step,
                                0.0,
                                (total - dur).max(0.0),
                            );
                            let ne = (ns + dur).min(total);
                            mv(s, a, id.clone(), ns, ne);
                        });
                }
                if let Some(rz) = &self.on_resize {
                    let rz_l = Rc::clone(rz);
                    let rz_r = Rc::clone(rz);
                    let id_l = task.id.clone();
                    let id_r = task.id.clone();
                    let orig_s = task.start;
                    let orig_e = task.end;
                    let left_h = el()
                        .key(format!("{key_str}:bar:{}:resize-start", task.id))
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .w(7.0)
                        .cursor(Cursor::ResizeX)
                        .hover_fill(bar_col.with_alpha(0.35))
                        .a11y_hidden(true)
                        .on_drag_from_press(move |s, a, drag| {
                            if !matches!(drag.phase, DragPhase::Move | DragPhase::End) {
                                return;
                            }
                            let du = (drag.dx / track_w) * total;
                            let ns = snap_gantt_unit(
                                orig_s + du,
                                snap_step,
                                0.0,
                                (orig_e - snap_step).max(0.0),
                            );
                            rz_l(s, a, id_l.clone(), ns, orig_e);
                        });
                    let right_h = el()
                        .key(format!("{key_str}:bar:{}:resize-end", task.id))
                        .absolute()
                        .right(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .w(7.0)
                        .cursor(Cursor::ResizeX)
                        .hover_fill(bar_col.with_alpha(0.35))
                        .a11y_hidden(true)
                        .on_drag_from_press(move |s, a, drag| {
                            if !matches!(drag.phase, DragPhase::Move | DragPhase::End) {
                                return;
                            }
                            let du = (drag.dx / track_w) * total;
                            let ne = snap_gantt_unit(
                                orig_e + du,
                                snap_step,
                                (orig_s + snap_step).min(total),
                                total,
                            );
                            rz_r(s, a, id_r.clone(), orig_s, ne);
                        });
                    bar = bar.child(left_h).child(right_h);
                }
                if let Some(pr) = &self.on_progress {
                    let pr = Rc::clone(pr);
                    let id = task.id.clone();
                    let orig_p = task.progress;
                    let bar_w = (track_w * w_frac).max(24.0);
                    let knob = el()
                        .key(format!("{key_str}:bar:{}:progress", task.id))
                        .absolute()
                        .start_frac(task.progress.clamp(0.04, 0.96))
                        .margin_start(-4.0)
                        .top(2.0)
                        .bottom(2.0)
                        .w(8.0)
                        .radius(4.0)
                        .fill(c.raised)
                        .border(1.5, bar_col)
                        .cursor(Cursor::ResizeX)
                        .a11y_hidden(true)
                        .on_drag_from_press(move |s, a, drag| {
                            if !matches!(drag.phase, DragPhase::Move | DragPhase::End) {
                                return;
                            }
                            let next = ((orig_p + drag.dx / bar_w) * 20.0).round() / 20.0;
                            pr(s, a, id.clone(), next.clamp(0.0, 1.0));
                        });
                    bar = bar.child(knob);
                }
                track = track
                    .child(el().w(0.0).grow(s_frac))
                    .child(bar)
                    .child(el().w(0.0).grow(t_frac));
            }

            let mut label_col = col().w(self.label_width).shrink(0.0).gap(1.0).child(
                text(task.name.clone())
                    .font_size(t.text.xs.size)
                    .weight(row_weight(t, is_sel))
                    .color(row_ink(t, is_sel))
                    .wrap(false),
            );
            if let Some(owner) = &task.owner {
                label_col = label_col.child(
                    text(owner.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                );
            }

            let mut r = row()
                .key(format!("{key_str}:task:{}", task.id))
                .role(Role::ListItem)
                .label(format!("{} ({:.0}%)", task.name, task.progress * 100.0))
                .selected(is_sel)
                .w_full()
                .h(row_h)
                .pad_xy(t.spacing.s3, 0.0)
                .gap(8.0)
                .align(Align::Center)
                .row_light(t, is_sel)
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(label_col)
                .child(track);

            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = task.id.clone();
                r = r.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            rows_col = rows_col.child(pressable(t, r, false));
        }

        if has_deps && task_count > 1 {
            let total_h = task_count as f32 * row_h + (task_count.saturating_sub(1) as f32);
            let vw = 1000.0f32;
            let mut dep_path = Path::new();
            for (to_idx, task) in self.tasks.iter().enumerate() {
                for dep_id in &task.depends_on {
                    if let Some(&(_, from_idx, _, from_end)) =
                        task_positions.iter().find(|(id, _, _, _)| id == dep_id)
                    {
                        let x0 = (from_end / total).clamp(0.0, 1.0) * vw;
                        let y0 = from_idx as f32 * (row_h + 1.0) + row_h * 0.5;
                        let x1 = (task.start / total).clamp(0.0, 1.0) * vw;
                        let y1 = to_idx as f32 * (row_h + 1.0) + row_h * 0.5;
                        let mid_y = (y0 + y1) * 0.5;
                        dep_path.move_to(Point::new(x0, y0));
                        dep_path.line_to(Point::new(x0 + 8.0, y0));
                        dep_path.line_to(Point::new(x0 + 8.0, mid_y));
                        dep_path.line_to(Point::new((x1 - 8.0).max(0.0), mid_y));
                        dep_path.line_to(Point::new((x1 - 8.0).max(0.0), y1));
                        dep_path.line_to(Point::new(x1, y1));
                        // Small arrowhead at target start
                        dep_path.move_to(Point::new((x1 - 5.0).max(0.0), y1 - 3.5));
                        dep_path.line_to(Point::new(x1, y1));
                        dep_path.line_to(Point::new((x1 - 5.0).max(0.0), y1 + 3.5));
                    }
                }
            }
            if !dep_path.is_empty() {
                let left_off = t.spacing.s3 + self.label_width + 8.0;
                rows_col = rows_col.child(
                    el().absolute()
                        .left(left_off)
                        .right(t.spacing.s3)
                        .top(0.0)
                        .h(total_h)
                        .ignore_pointer()
                        .a11y_hidden(true)
                        .child(
                            path(dep_path)
                                .view_box_stretched(Rect::new(0.0, 0.0, vw, total_h))
                                .w_full()
                                .h(total_h)
                                .path_stroke(c.text_muted.with_alpha(0.55), 1.25),
                        ),
                );
            }
        }

        let body = col()
            .w_full()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(rows_col);
        let body = match track_fixed_w {
            Some(tw) => body.w(beside_track + tw),
            None => body,
        };
        let body = row().key(scroll_key).w_full().scroll_x().child(body);

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(region_label)
            .w_full()
            .clip()
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gantt_task_clamps_bounds_and_progress() {
        let t = GanttTask::new("1", "Ship", -1.0, 0.0, 1.5);
        assert_eq!(t.start, 0.0);
        assert!(t.end > t.start);
        assert_eq!(t.progress, 1.0);
        let m = GanttTask::milestone("m", "v1.0", 3.5);
        assert!(m.milestone);
    }

    #[test]
    fn snap_gantt_unit_snaps_and_clamps() {
        assert_eq!(snap_gantt_unit(1.13, 0.25, 0.0, 4.0), 1.25);
        assert_eq!(snap_gantt_unit(-0.5, 0.25, 0.0, 4.0), 0.0);
        assert_eq!(snap_gantt_unit(5.0, 0.25, 0.0, 4.0), 4.0);
    }
}
