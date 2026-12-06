//! Roadmap / project schedule [`GanttChart`] (inspired by Linear Roadmaps & DHTMLX Gantt):
//! task list column, vertical bucket gridlines, time-bucket ruler header with aligned "Today"
//! pill, proportional schedule bars with completion fill & percentage badge, and milestone
//! diamonds.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Family, Key, Role, col, el, row, text};

use crate::choice::Tone;
use crate::look::{Handler, held, hover, pressable, quick, selected_fill, tone_color, tone_tint};

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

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
}

/// Interactive horizontal project timeline / Gantt chart.
pub struct GanttChart<S> {
    key: Key,
    buckets: Vec<String>,
    tasks: Vec<GanttTask>,
    today_at: Option<f32>,
    selected: Option<String>,
    label_width: f32,
    on_select: Option<Handler<S, String>>,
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
            on_select: None,
        }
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
                            .font_size(scaled(t, 11.0))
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

        let header = row()
            .w_full()
            .h(scaled(t, 30.0))
            .pad_xy(t.spacing.s3, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .fill(c.sunken)
            .child(
                text("Milestone")
                    .w(self.label_width)
                    .shrink(0.0)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted),
            )
            .child(bucket_row);

        let mut rows_col = col().w_full();
        for (i, task) in self.tasks.into_iter().enumerate() {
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

            let mut track = row()
                .w(0.0)
                .grow(1.0)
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

            if task.milestone {
                let mf = (task.start / total).clamp(0.02, 0.96);
                track = track
                    .child(el().w(0.0).grow(mf))
                    .child(
                        el().size(11.0, 11.0)
                            .shrink(0.0)
                            .radius(2.0)
                            .fill(bar_col)
                            .rotate(45.0),
                    )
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
                let bar = row()
                    .w(0.0)
                    .grow(w_frac)
                    .h(scaled(t, 20.0))
                    .radius(5.0)
                    .fill(bar_bg)
                    .border(1.0, bar_col.with_alpha(0.35))
                    .clip()
                    .align(Align::Center)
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
                            .child(
                                text(pct_txt)
                                    .family(Family::Mono)
                                    .font_size(scaled(t, 11.0))
                                    .weight(t.text.weight.semibold)
                                    .color(if task.progress >= 0.35 {
                                        on_bar
                                    } else {
                                        c.text_strong
                                    }),
                            ),
                    );
                track = track
                    .child(el().w(0.0).grow(s_frac))
                    .child(bar)
                    .child(el().w(0.0).grow(t_frac));
            }

            let mut label_col = col().w(self.label_width).shrink(0.0).gap(1.0).child(
                text(task.name.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .wrap(false),
            );
            if let Some(owner) = task.owner {
                label_col = label_col.child(
                    text(owner)
                        .font_size(scaled(t, 11.0))
                        .color(c.text_faint)
                        .wrap(false),
                );
            }

            let mut r = row()
                .key(format!("{key_str}:task:{}", task.id))
                .role(Role::ListItem)
                .label(format!("{} ({:.0}%)", task.name, task.progress * 100.0))
                .selected(is_sel)
                .w_full()
                .h(scaled(t, 36.0))
                .pad_xy(t.spacing.s3, 0.0)
                .gap(8.0)
                .align(Align::Center)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel {
                    crate::look::hover_selected(t)
                } else {
                    hover(t)
                })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(label_col)
                .child(track);

            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = task.id;
                r = r.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            rows_col = rows_col.child(pressable(t, r, false));
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label("Project roadmap")
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(header)
            .child(el().w_full().h(1.0).fill(c.line))
            .child(rows_col)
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
}
