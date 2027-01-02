//! Interactive telemetry components and responsive section previews:
//! [`PetalChart`], [`RotationRuler`], [`ApiHealthMonitor`], [`TokenUsageChart`],
//! [`NotificationStack`], and [`SectionPreview`].

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Builtin, Cap, Color, Cursor, Cx, DragEvent, DragPhase, El, Family, Justify,
    Key, KeyEvent, Path, Point, Rect, Role, TextAlign, col, el, icon, path, row, text,
};

use crate::breakpoint::{is_narrow, is_under, row_or_col, row_or_wrap, scrolled_if};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::{Tone, roving_keys, roving_stop};
use crate::data_theme::run_outward;
use crate::dataviz_charts::{StackedBar, StackedBarChart, StackedSeries};
use crate::divider::Divider;
use crate::look::{
    Action, Handler, draw_in, expand_spring, held, hover, hover_selected, notice_enter,
    notice_exit, quick, reveal_slip, selected_fill, slip_spring, tone_color, tone_tint,
};
use crate::segment_track::{Segment, SegmentTrack};
use crate::tag::{Tag, TagSize};
use crate::telemetry::{Tracker, TrackerSlice};

// ---------------------------------------------------------------------------
// 1. PetalChart (Radial Bar Chart on Ruler-Ringed Tracks)
// ---------------------------------------------------------------------------

/// One radial petal inside a [`PetalChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct PetalSlice {
    /// Category label.
    pub label: String,
    /// Numeric value (`0.0..=100.0` percentage by default).
    pub value: f32,
    /// Formatted unit label (e.g. `"88%"` or `"4.2 ms"`).
    pub readout: String,
    /// Semantic accent tone.
    pub tone: Tone,
}

impl PetalSlice {
    /// Creates a radial petal slice with `label`, normalized `value` (`0.0..=100.0`), `readout`,
    /// and semantic `tone`.
    pub fn new(
        label: impl Into<String>,
        value: f32,
        readout: impl Into<String>,
        tone: Tone,
    ) -> PetalSlice {
        PetalSlice {
            label: label.into(),
            value: value.clamp(0.0, 100.0),
            readout: readout.into(),
            tone,
        }
    }
}

/// Computes the `(x, y)` point on a circle of center `(cx, cy)` and `radius` at `angle_rad`.
pub fn petal_endpoint(cx: f32, cy: f32, radius: f32, angle_rad: f32) -> Point {
    Point::new(cx + radius * angle_rad.cos(), cy + radius * angle_rad.sin())
}

/// Soft radial bar chart featuring rounded GPU vector petals over concentric ruler-ringed tracks
/// with interactive click focus and live detail readout.
pub struct PetalChart<S> {
    key: Key,
    label: String,
    petals: Vec<PetalSlice>,
    focused: Option<usize>,
    hovered: Option<usize>,
    center: Option<(String, String)>,
    on_focus: Option<Handler<S, Option<usize>>>,
    on_hover: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> PetalChart<S> {
    /// Creates a radial petal chart.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        petals: impl IntoIterator<Item = PetalSlice>,
    ) -> PetalChart<S> {
        PetalChart {
            key: key.into(),
            label: label.into(),
            petals: petals.into_iter().collect(),
            focused: None,
            hovered: None,
            center: None,
            on_focus: None,
            on_hover: None,
        }
    }

    /// Sets the currently focused petal index.
    pub fn focused(mut self, index: Option<usize>) -> Self {
        self.focused = index;
        self
    }

    /// The petal the pointer is on: the hub writes it, over the focused one.
    pub fn hovered(mut self, index: Option<usize>) -> Self {
        self.hovered = index;
        self
    }

    /// What the hub writes when no petal is focused or hovered: a value and a caption under
    /// it. Unset, the hub writes the petals' mean value as a percentage.
    pub fn center(mut self, value: impl Into<String>, caption: impl Into<String>) -> Self {
        self.center = Some((value.into(), caption.into()));
        self
    }

    /// Called when the user selects or clears a focused petal.
    pub fn on_focus(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_focus = Some(Rc::new(f));
        self
    }

    /// Called with the petal the pointer comes onto, on the dial or in the legend, and with
    /// `None` when it leaves the chart.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the petal chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let size = 216.0_f32;
        let center = size * 0.5;
        let r_inner = 46.0_f32;
        let r_outer = 96.0_f32;
        let r_start = r_inner + 8.0;
        let width = 12.0_f32;
        let view = Rect::new(0.0, 0.0, size, size);
        // The pointer's petal, else the focused one, is lit; the others step back.
        let lit = self.hovered.or(self.focused);

        // Hairline rings at a quarter, a half, three quarters and the whole of the scale.
        let mut rings = Path::new();
        for step in [0.25_f32, 0.50, 0.75, 1.0] {
            let r = r_start + (r_outer - r_start) * step;
            rings.arc(Point::new(center, center), r, r, -FRAC_PI_2, TAU - 0.001);
        }

        let n = self.petals.len().max(1);
        let angle_of = |i: usize| -FRAC_PI_2 + (i as f32 / n as f32) * TAU;
        let mut tracks = Path::new();
        for i in 0..n {
            tracks.move_to(petal_endpoint(center, center, r_start, angle_of(i)));
            tracks.line_to(petal_endpoint(center, center, r_outer, angle_of(i)));
        }

        let layer = |p: Path| {
            path(p)
                .view_box(view)
                .size(size, size)
                .absolute()
                .left(0.0)
                .top(0.0)
        };
        let mut dial = el()
            .key(format!("{key}:dial"))
            .size(size, size)
            .shrink(0.0)
            .child(layer(rings).path_stroke(c.line, 1.0))
            .child(
                layer(tracks)
                    .path_stroke(c.line_strong.with_alpha(0.16), width)
                    .stroke_cap(Cap::Round),
            );

        for (i, p) in self.petals.iter().enumerate() {
            let angle = angle_of(i);
            let frac = (p.value / 100.0).clamp(0.04, 1.0);
            let reach = r_start + (r_outer - r_start) * frac;
            let mut seg = Path::new();
            seg.move_to(petal_endpoint(center, center, r_start, angle));
            seg.line_to(petal_endpoint(center, center, reach, angle));
            let on = lit.is_none_or(|l| l == i);
            // Each petal grows out of the hub, one after another round the dial.
            dial = dial.child(
                layer(seg)
                    .key(format!("{key}:petal:{i}"))
                    .path_stroke_gradient(
                        // Out from the hub, strongest at its tip.
                        run_outward(
                            (r_start, tone_color(t, p.tone).with_alpha(0.35)),
                            (r_outer, tone_color(t, p.tone)),
                        ),
                        if lit == Some(i) { width + 2.0 } else { width },
                    )
                    .stroke_cap(Cap::Round)
                    .opacity(if on { 1.0 } else { 0.28 })
                    .animate(quick(t))
                    .enter(draw_in(t, i)),
            );
        }
        // A target over each petal's track, for the pointer.
        for i in 0..self.petals.len() {
            let mid = petal_endpoint(center, center, (r_start + r_outer) * 0.5, angle_of(i));
            let hit = 30.0;
            let mut target = el()
                .key(format!("{key}:hit:{i}"))
                .absolute()
                .left(mid.x - hit * 0.5)
                .top(mid.y - hit * 0.5)
                .size(hit, hit)
                .radius(hit * 0.5);
            if let Some(cb) = self.on_hover.clone() {
                target = target.on_hover_with(move |s, a, over| {
                    if over {
                        cb(s, a, Some(i));
                    }
                });
            }
            if let Some(cb) = self.on_focus.clone() {
                let next = if self.focused == Some(i) {
                    None
                } else {
                    Some(i)
                };
                target = target
                    .cursor(Cursor::Pointer)
                    .on_press_with(move |s, a| cb(s, a, next));
            }
            dial = dial.child(target);
        }

        let (hub_key, hub_val, hub_cap) = match lit.and_then(|i| self.petals.get(i)) {
            Some(p) => (
                format!("{key}:hub:{}", lit.unwrap_or(0)),
                p.readout.clone(),
                p.label.clone(),
            ),
            None => {
                let (value, caption) = self.center.clone().unwrap_or_else(|| {
                    let avg = if self.petals.is_empty() {
                        0.0
                    } else {
                        self.petals.iter().map(|p| p.value).sum::<f32>() / self.petals.len() as f32
                    };
                    (format!("{avg:.0}%"), String::new())
                });
                (format!("{key}:hub"), value, caption)
            }
        };
        let hub_d = (r_inner * 2.0) - 4.0;
        let mut hub_words = col()
            .key(hub_key)
            .center()
            .gap(2.0)
            .enter(reveal_slip(4.0))
            .child(
                text(hub_val)
                    .family(Family::Mono)
                    .font_size(t.text.lg.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .wrap(false),
            );
        if !hub_cap.is_empty() {
            hub_words = hub_words.child(
                text(hub_cap)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        dial = dial.child(
            col()
                .absolute()
                .left(center - hub_d * 0.5)
                .top(center - hub_d * 0.5)
                .size(hub_d, hub_d)
                .radius(t.radii.pill)
                .fill(c.raised)
                .border(1.0, c.line)
                .center()
                .clip()
                .child(hub_words),
        );

        // The legend is a list of options, not buttons: its rows never zoom on press. It is one
        // Tab stop, and the arrows walk its options and select the one they reach.
        let leg_key = {
            let key = key.clone();
            move |i: usize| format!("{key}-leg-{i}")
        };
        let n_petals = self.petals.len();
        let stop = roving_stop(cx, n_petals, &leg_key, self.focused);
        let mut legend = col().role(Role::ListBox).grow(1.0).gap(2.0);
        if is_narrow(cx) {
            // It is under the dial there.
            legend = legend.w_full();
        }
        for (i, p) in self.petals.iter().enumerate() {
            let is_sel = self.focused == Some(i);
            let strong = lit == Some(i);
            let next_sel = if is_sel { None } else { Some(i) };
            let mut item = row()
                .key(leg_key(i))
                .role(Role::Option)
                .label(format!("{}: {}", p.label, p.readout))
                .selected(is_sel)
                .w_full()
                .align(Align::Center)
                .pad_xy(10.0, 7.0)
                .gap(10.0)
                .radius(t.radii.medium)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    el().size(8.0, 8.0)
                        .radius(t.radii.pill)
                        .fill(tone_color(t, p.tone))
                        .shrink(0.0),
                )
                .child(
                    text(p.label.clone())
                        .font_size(t.text.sm.size)
                        .weight(if strong {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if strong || lit.is_none() {
                            c.text_strong
                        } else {
                            c.text_body
                        })
                        .grow(1.0)
                        .wrap(false),
                )
                .child(
                    text(p.readout.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(if strong {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if strong { c.text_strong } else { c.text_muted })
                        .text_align(TextAlign::Right)
                        .shrink(0.0)
                        .wrap(false),
                );
            if let Some(cb) = self.on_hover.clone() {
                item = item.on_hover_with(move |s, a, over| {
                    if over {
                        cb(s, a, Some(i));
                    }
                });
            }
            if let Some(cb) = self.on_focus.clone() {
                item = item
                    .cursor(Cursor::Pointer)
                    .focus_ring(c.focus_ring)
                    .on_press_with({
                        let me = leg_key(i);
                        move |s, a| {
                            cb(s, a, next_sel);
                            a.focus(me.clone());
                        }
                    });
                if i == stop {
                    item = item.focusable();
                }
            }
            legend = legend.child(item);
        }
        if let Some(cb) = self.on_focus.clone() {
            legend = roving_keys(legend, n_petals, stop, leg_key, move |s, a, to| {
                cb(s, a, Some(to));
            });
        }

        let mut body = row_or_col(is_narrow(cx))
            .key(self.key)
            .role(Role::Region)
            .label(self.label)
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s5)
            .align(Align::Center)
            .child(dial)
            .child(legend);
        if let Some(cb) = self.on_hover {
            body = body.on_hover_with(move |s, a, over| {
                if !over {
                    cb(s, a, None);
                }
            });
        }
        card_frame(t, CardStyle::Raised, body)
    }
}

// ---------------------------------------------------------------------------
// 2. RotationRuler (Precision Straightening Ruler)
// ---------------------------------------------------------------------------

/// Clamps a straightening angle into `-45.0..=45.0` degrees with subtle center snap near `0.0`.
/// Non-finite inputs return `0.0`.
pub fn clamp_rotation(degrees: f32) -> f32 {
    if !degrees.is_finite() {
        return 0.0;
    }
    let clamped = degrees.clamp(-45.0, 45.0);
    if clamped.abs() < 0.75 { 0.0 } else { clamped }
}

/// Photo and canvas straightening control featuring a live GPU vector tilted horizon preview,
/// tick-marked horizontal ruler (`-45°` to `+45°`) with a `0°` center detent, and step nudging.
pub struct RotationRuler<S> {
    key: Key,
    label: String,
    degrees: f32,
    on_change: Option<Handler<S, f32>>,
}

impl<S: 'static> RotationRuler<S> {
    /// Creates a rotation ruler at `degrees` (`-45.0..=45.0`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, degrees: f32) -> RotationRuler<S> {
        RotationRuler {
            key: key.into(),
            label: label.into(),
            degrees: clamp_rotation(degrees),
            on_change: None,
        }
    }

    /// Called when the angle changes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the rotation ruler element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let deg = self.degrees;
        let rad = deg.to_radians();

        let pw = 296.0_f32;
        let ph = 86.0_f32;
        let pcx = pw * 0.5;
        let pcy = ph * 0.5;
        let pview = Rect::new(0.0, 0.0, pw, ph);

        let mut grid = Path::new();
        for f in [1.0 / 3.0, 2.0 / 3.0] {
            grid.move_to(Point::new(pw * f, 0.0));
            grid.line_to(Point::new(pw * f, ph));
            grid.move_to(Point::new(0.0, ph * f));
            grid.line_to(Point::new(pw, ph * f));
        }

        let span = 128.0_f32;
        let dx = span * rad.cos();
        let dy = span * rad.sin();
        let mut horizon = Path::new();
        horizon.move_to(Point::new(pcx - dx, pcy - dy));
        horizon.line_to(Point::new(pcx + dx, pcy + dy));

        let level_col = if deg.abs() < 0.01 {
            c.success
        } else {
            c.accent
        };

        let preview = el()
            .size(pw, ph)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
            .clip()
            .child(
                path(grid)
                    .view_box(pview)
                    .path_stroke(c.line, 1.0)
                    .size(pw, ph)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(horizon)
                    .view_box(pview)
                    .path_stroke(level_col, 2.0)
                    .stroke_cap(Cap::Round)
                    .size(pw, ph)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                el().absolute()
                    .left(pcx - 4.0)
                    .top(pcy - 4.0)
                    .size(8.0, 8.0)
                    .radius(t.radii.pill)
                    .fill(c.raised)
                    .border(2.0, level_col),
            );

        let rw = 296.0_f32;
        let rh = 34.0_f32;
        let rview = Rect::new(0.0, 0.0, rw, rh);
        let ticks = 37usize;
        let mut minor_path = Path::new();
        let mut major_path = Path::new();
        for i in 0..ticks {
            let frac = i as f32 / (ticks - 1) as f32;
            let x = 10.0 + frac * (rw - 20.0);
            if i % 6 == 0 {
                major_path.move_to(Point::new(x, 6.0));
                major_path.line_to(Point::new(x, 26.0));
            } else {
                minor_path.move_to(Point::new(x, 12.0));
                minor_path.line_to(Point::new(x, 22.0));
            }
        }
        let needle_frac = (deg + 45.0) / 90.0;
        let needle_x = 10.0 + needle_frac * (rw - 20.0);

        let deg_str = if deg > 0.0 {
            format!("+{deg:.1}°")
        } else {
            format!("{deg:.1}°")
        };

        let a11y_label = if self.label.is_empty() {
            "Rotation angle".to_string()
        } else {
            self.label.clone()
        };

        let mut ruler_strip = el()
            .key(self.key.clone())
            .role(Role::Slider)
            .label(a11y_label)
            .range(deg as f64, -45.0, 45.0, 1.0)
            .value_text(deg_str.clone())
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .cursor(Cursor::Grab)
            .radius(t.radii.small)
            .size(rw, rh)
            .child(
                path(minor_path)
                    .view_box(rview)
                    .path_stroke(c.line_strong, 1.0)
                    .size(rw, rh)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(major_path)
                    .view_box(rview)
                    .path_stroke(c.text_muted, 1.5)
                    .size(rw, rh)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                el().absolute()
                    .left(needle_x - 1.5)
                    .top(2.0)
                    .size(3.0, rh - 4.0)
                    .radius(t.radii.pill)
                    .fill(level_col)
                    .animate(slip_spring()),
            );

        if let Some(cb) = &self.on_change {
            let key_cb = Rc::clone(cb);
            let adjust_cb = Rc::clone(cb);
            let drag_cb = Rc::clone(cb);
            let slider_key = self.key.clone();
            ruler_strip = ruler_strip
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let step = if m.shift { 5.0 } else { 1.0 };
                    let to = match ev.key.as_str() {
                        "ArrowRight" if a.rtl() => deg - step,
                        "ArrowLeft" if a.rtl() => deg + step,
                        "ArrowRight" | "ArrowUp" => deg + step,
                        "ArrowLeft" | "ArrowDown" => deg - step,
                        "PageUp" => deg + 5.0,
                        "PageDown" => deg - 5.0,
                        "Home" => -45.0,
                        "End" => 45.0,
                        "0" => 0.0,
                        _ => return false,
                    };
                    key_cb(s, a, clamp_rotation(to));
                    true
                })
                .on_adjust_with(move |s, a, adjust| {
                    let to = match adjust {
                        Adjust::Increment => deg + 1.0,
                        Adjust::Decrement => deg - 1.0,
                        Adjust::Set(v) if v.is_finite() => v.clamp(-45.0, 45.0) as f32,
                        Adjust::Set(_) => return,
                    };
                    adjust_cb(s, a, clamp_rotation(to));
                })
                .on_drag_with(move |s, a, ev: DragEvent| {
                    if ev.phase == DragPhase::End {
                        return;
                    }
                    if ev.phase == DragPhase::Start {
                        a.focus(slider_key.clone());
                    }
                    let room = (ev.size.w - 20.0).max(1.0);
                    let x = if ev.rtl { ev.size.w - ev.at.x } else { ev.at.x };
                    let frac = ((x - 10.0) / room).clamp(0.0, 1.0);
                    let raw = (-45.0 + frac * 90.0).round();
                    drag_cb(s, a, clamp_rotation(raw));
                });
        }

        let mut nudges = row().w_full().gap(6.0).align(Align::Center);
        let presets: [(&str, f32); 5] = [
            ("-15°", clamp_rotation(deg - 15.0)),
            ("-1°", clamp_rotation(deg - 1.0)),
            ("Reset", 0.0),
            ("+1°", clamp_rotation(deg + 1.0)),
            ("+15°", clamp_rotation(deg + 15.0)),
        ];
        for (idx, (lbl, target)) in presets.into_iter().enumerate() {
            let mut btn = Button::new(format!("{}-nudge-{idx}", self.key), lbl)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Compact);
            if let Some(cb) = self.on_change.clone() {
                btn = btn.on_press(move |s, a| cb(s, a, target));
            }
            nudges = nudges.child(btn.build(cx).label(format!("Rotate {lbl}")).grow(1.0));
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .w_full()
                .pad(t.spacing.s4)
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .child(
                            text(self.label)
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong)
                                .grow(1.0),
                        )
                        .child(
                            text(deg_str)
                                .family(Family::Mono)
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(level_col),
                        ),
                )
                .child(row().w_full().center().child(preview))
                .child(row().w_full().center().child(ruler_strip))
                .child(nudges),
        )
    }
}

// ---------------------------------------------------------------------------
// 3. ApiHealthMonitor (30-Check Latency Bar Strip)
// ---------------------------------------------------------------------------

/// Status of one endpoint check in [`ApiHealthMonitor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthState {
    /// Healthy 2xx response within latency SLO.
    Healthy,
    /// Slow or partially degraded response.
    Degraded,
    /// Failed or timed-out check.
    Outage,
}

impl HealthState {
    fn label(self) -> &'static str {
        match self {
            HealthState::Healthy => "Operational",
            HealthState::Degraded => "Degraded",
            HealthState::Outage => "Outage",
        }
    }

    fn tone(self) -> Tone {
        match self {
            HealthState::Healthy => Tone::Success,
            HealthState::Degraded => Tone::Warning,
            HealthState::Outage => Tone::Danger,
        }
    }
}

/// One historical endpoint ping sample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthCheck {
    /// Sample label (e.g. `"14m ago"`).
    pub when: String,
    /// Round-trip latency in milliseconds.
    pub latency_ms: u32,
    /// HTTP status code (e.g. `200`, `429`, `503`).
    pub status_code: u16,
    /// Classification for this check.
    pub state: HealthState,
}

impl HealthCheck {
    /// Creates an endpoint check sample.
    pub fn new(
        when: impl Into<String>,
        latency_ms: u32,
        status_code: u16,
        state: HealthState,
    ) -> HealthCheck {
        HealthCheck {
            when: when.into(),
            latency_ms,
            status_code,
            state,
        }
    }
}

/// Computes percentage uptime across `checks` (counting [`HealthState::Outage`] as down).
pub fn uptime_pct(checks: &[HealthCheck]) -> f32 {
    if checks.is_empty() {
        return 100.0;
    }
    let up = checks
        .iter()
        .filter(|c| c.state != HealthState::Outage)
        .count();
    (up as f32 / checks.len() as f32) * 100.0
}

/// Computes the p95 latency in milliseconds across `checks`.
pub fn p95_latency(checks: &[HealthCheck]) -> u32 {
    if checks.is_empty() {
        return 0;
    }
    let mut vals: Vec<u32> = checks.iter().map(|c| c.latency_ms).collect();
    vals.sort_unstable();
    let idx = ((vals.len() as f32 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(vals.len() - 1);
    vals[idx]
}

/// Endpoint health monitor displaying the last 30 checks as interactive latency bars with live
/// uptime, p95 latency, ping trigger, and incident simulator.
pub struct ApiHealthMonitor<S> {
    key: Key,
    endpoint: String,
    checks: Vec<HealthCheck>,
    selected: Option<usize>,
    incident_active: bool,
    on_select: Option<Handler<S, usize>>,
    on_ping: Option<Action<S>>,
    on_toggle_incident: Option<Action<S>>,
}

impl<S: 'static> ApiHealthMonitor<S> {
    /// Creates an API health monitor for `endpoint` with historical `checks`.
    pub fn new(
        key: impl Into<Key>,
        endpoint: impl Into<String>,
        checks: impl IntoIterator<Item = HealthCheck>,
    ) -> ApiHealthMonitor<S> {
        ApiHealthMonitor {
            key: key.into(),
            endpoint: endpoint.into(),
            checks: checks.into_iter().collect(),
            selected: None,
            incident_active: false,
            on_select: None,
            on_ping: None,
            on_toggle_incident: None,
        }
    }

    /// Sets the inspected check bar index.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Whether the incident simulation mode is active.
    pub fn incident_active(mut self, active: bool) -> Self {
        self.incident_active = active;
        self
    }

    /// Called when a latency bar is clicked.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called when the user presses `Ping`.
    pub fn on_ping(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_ping = Some(Rc::new(f));
        self
    }

    /// Called when the user toggles the incident simulator.
    pub fn on_toggle_incident(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_incident = Some(Rc::new(f));
        self
    }

    /// Builds the API health monitor element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        // The endpoint, its state and two buttons on a line need more than a phone does.
        let narrow = is_under(cx, 600.0);

        let latest_state = self
            .checks
            .last()
            .map_or(HealthState::Healthy, |ch| ch.state);
        let overall = if self.incident_active {
            HealthState::Outage
        } else {
            latest_state
        };
        let status_tone = overall.tone();
        let uptime = uptime_pct(&self.checks);
        let p95 = p95_latency(&self.checks);
        let max_ms = self
            .checks
            .iter()
            .map(|ch| ch.latency_ms)
            .max()
            .unwrap_or(100)
            .max(60) as f32;

        let mut ping_btn = Button::new(format!("{}-ping", self.key), "Ping")
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Compact)
            .icon(Builtin::Zap);
        if let Some(cb) = self.on_ping.clone() {
            ping_btn = ping_btn.on_press(move |s, a| cb(s, a));
        }
        let ping_btn = ping_btn.build(cx).label("Ping endpoint");

        let mut inc_btn = Button::new(
            format!("{}-inc", self.key),
            if self.incident_active {
                "Resolve incident"
            } else {
                "Simulate outage"
            },
        )
        .variant(ButtonVariant::Outline)
        .size(ButtonSize::Compact)
        .danger(self.incident_active);
        if let Some(cb) = self.on_toggle_incident.clone() {
            inc_btn = inc_btn.on_press(move |s, a| cb(s, a));
        }
        let inc_btn = inc_btn.build(cx).label("Simulate incident");

        let slices: Vec<TrackerSlice> = self
            .checks
            .iter()
            .enumerate()
            .map(|(i, ch)| {
                TrackerSlice::new(
                    ch.state.tone(),
                    format!("Check {}: {} ms", i + 1, ch.latency_ms),
                )
            })
            .collect();
        let ratios: Vec<f32> = self
            .checks
            .iter()
            .map(|ch| (ch.latency_ms as f32 / max_ms).clamp(0.18, 1.0))
            .collect();
        let mut tracker = Tracker::new(
            format!("{}-bars", self.key),
            format!("{} health history", self.endpoint),
            slices,
        )
        .height(56.0)
        .height_ratios(ratios)
        .show_header(false)
        .selected(self.selected);
        if let Some(cb) = self.on_select {
            tracker = tracker.on_select(move |s, a, i| cb(s, a, i));
        }
        let bars = tracker.build(cx);

        let inspect = self
            .selected
            .and_then(|i| self.checks.get(i).map(|ch| (i, ch)))
            .or_else(|| self.checks.last().map(|ch| (self.checks.len() - 1, ch)));

        let footer = match inspect {
            Some((idx, ch)) => row_or_wrap(narrow)
                .w_full()
                .align(Align::Center)
                .gap(16.0)
                .child(
                    text(format!("Check #{}", idx + 1))
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                )
                .child(
                    text(format!("{} ms", ch.latency_ms))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                )
                .child(
                    text(format!("HTTP {}", ch.status_code))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(tone_color(t, ch.state.tone())),
                )
                .child(el().grow(1.0))
                .child(
                    text(ch.when.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            None => row().child(
                text("No checks recorded")
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            ),
        };

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label(format!("API health {}", self.endpoint))
                .w_full()
                .pad(t.spacing.s4)
                .gap(12.0)
                .child(
                    row_or_wrap(narrow)
                        .w_full()
                        .align(Align::Center)
                        .gap(10.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(
                                    row_or_wrap(narrow)
                                        .align(Align::Center)
                                        .gap(8.0)
                                        .child(
                                            text(self.endpoint)
                                                .family(Family::Mono)
                                                .font_size(t.text.sm.size)
                                                .weight(t.text.weight.semibold)
                                                .color(c.text_strong),
                                        )
                                        .child(
                                            row()
                                                .pad_xy(7.0, 2.0)
                                                .radius(t.radii.pill)
                                                .fill(tone_tint(t, status_tone))
                                                .child(
                                                    text(overall.label())
                                                        .font_size(t.text.xs.size)
                                                        .weight(t.text.weight.medium)
                                                        .color(tone_color(t, status_tone)),
                                                ),
                                        ),
                                )
                                .child(
                                    row()
                                        .gap(14.0)
                                        .child(
                                            text(format!("{uptime:.2}% uptime"))
                                                .family(Family::Mono)
                                                .font_size(t.text.xs.size)
                                                .color(c.text_muted),
                                        )
                                        .child(
                                            text(format!("{p95} ms p95"))
                                                .family(Family::Mono)
                                                .font_size(t.text.xs.size)
                                                .color(c.text_muted),
                                        ),
                                ),
                        )
                        .child(ping_btn)
                        .child(inc_btn),
                )
                .child(bars)
                .child(Divider::horizontal().build(cx))
                .child(footer),
        )
    }
}

// ---------------------------------------------------------------------------
// 4. TokenUsageChart (Stacked Daily LLM Token Usage)
// ---------------------------------------------------------------------------

/// One LLM model series inside [`TokenUsageChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct TokenModel {
    /// Display name (e.g. `"Pro"`).
    pub name: String,
    /// Semantic tone for stacked segments.
    pub tone: Tone,
    /// USD cost per million tokens.
    pub usd_per_m: f32,
}

impl TokenModel {
    /// Creates a token model series descriptor.
    pub fn new(name: impl Into<String>, tone: Tone, usd_per_m: f32) -> TokenModel {
        TokenModel {
            name: name.into(),
            tone,
            usd_per_m: usd_per_m.max(0.0),
        }
    }
}

/// One day's token usage (in thousands of tokens) per model series.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenDay {
    /// Short day label (e.g. `"Mon"`).
    pub day: String,
    /// Token count in thousands (`k`) for each model in order.
    pub thousands_by_model: Vec<f32>,
}

impl TokenDay {
    /// Creates a daily usage sample.
    pub fn new(day: impl Into<String>, thousands_by_model: impl Into<Vec<f32>>) -> TokenDay {
        TokenDay {
            day: day.into(),
            thousands_by_model: thousands_by_model.into(),
        }
    }
}

/// Computes `(total_thousands, total_usd)` across all `days` for active models in `enabled_mask`.
pub fn filtered_token_totals(
    models: &[TokenModel],
    days: &[TokenDay],
    enabled_mask: &[bool],
) -> (f32, f32) {
    let mut total_k = 0.0_f32;
    let mut total_usd = 0.0_f32;
    for d in days {
        for (mi, &k) in d.thousands_by_model.iter().enumerate() {
            if enabled_mask.get(mi).copied().unwrap_or(true) {
                total_k += k;
                if let Some(m) = models.get(mi) {
                    total_usd += (k / 1000.0) * m.usd_per_m;
                }
            }
        }
    }
    (total_k, total_usd)
}

/// Daily stacked LLM token consumption chart with interactive per-model series toggles, spend
/// metrics, and clickable per-day breakdown.
pub struct TokenUsageChart<S> {
    key: Key,
    models: Vec<TokenModel>,
    days: Vec<TokenDay>,
    enabled: Vec<bool>,
    selected_day: usize,
    on_toggle_model: Option<Handler<S, usize>>,
    on_select_day: Option<Handler<S, usize>>,
}

impl<S: 'static> TokenUsageChart<S> {
    /// Creates a daily stacked token usage chart.
    pub fn new(
        key: impl Into<Key>,
        models: impl IntoIterator<Item = TokenModel>,
        days: impl IntoIterator<Item = TokenDay>,
    ) -> TokenUsageChart<S> {
        let models: Vec<TokenModel> = models.into_iter().collect();
        let enabled = vec![true; models.len()];
        let days: Vec<TokenDay> = days.into_iter().collect();
        let selected_day = days.len().saturating_sub(1);
        TokenUsageChart {
            key: key.into(),
            models,
            days,
            enabled,
            selected_day,
            on_toggle_model: None,
            on_select_day: None,
        }
    }

    /// Sets which model series are active.
    pub fn enabled(mut self, mask: impl Into<Vec<bool>>) -> Self {
        self.enabled = mask.into();
        self
    }

    /// Sets the selected day index for the bottom breakdown strip.
    pub fn selected_day(mut self, idx: usize) -> Self {
        if !self.days.is_empty() {
            self.selected_day = idx.min(self.days.len() - 1);
        }
        self
    }

    /// Called when the user toggles a model pill.
    pub fn on_toggle_model(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_toggle_model = Some(Rc::new(f));
        self
    }

    /// Called when the user selects a day column.
    pub fn on_select_day(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select_day = Some(Rc::new(f));
        self
    }

    /// Builds the token usage chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (total_k, total_usd) = filtered_token_totals(&self.models, &self.days, &self.enabled);
        let total_label = if total_k >= 1000.0 {
            format!("{:.2}M tokens", total_k / 1000.0)
        } else {
            format!("{total_k:.0}k tokens")
        };

        let mut pills = row().gap(6.0).wrap(true).align(Align::Center);
        for (mi, m) in self.models.iter().enumerate() {
            let on = self.enabled.get(mi).copied().unwrap_or(true);
            let mut pill = Tag::new(m.name.clone())
                .key(format!("{}-mod-{mi}", self.key))
                .tone(if on { m.tone } else { Tone::Neutral })
                .size(TagSize::Medium);
            if let Some(cb) = self.on_toggle_model.clone() {
                pill = pill.on_press(move |s, a| cb(s, a, mi));
            }
            pills = pills.child(
                pill.build(cx)
                    .label(format!("Toggle {}", m.name))
                    .checked(on),
            );
        }

        let enabled_indices: Vec<usize> = (0..self.models.len())
            .filter(|&mi| self.enabled.get(mi).copied().unwrap_or(true))
            .collect();
        let series: Vec<StackedSeries> = enabled_indices
            .iter()
            .map(|&mi| {
                let m = &self.models[mi];
                StackedSeries::new(m.name.clone(), m.tone)
            })
            .collect();
        let bars: Vec<StackedBar> = self
            .days
            .iter()
            .map(|d| {
                let vals = enabled_indices
                    .iter()
                    .map(|&mi| f64::from(d.thousands_by_model.get(mi).copied().unwrap_or(0.0)))
                    .collect::<Vec<_>>();
                StackedBar::new(d.day.clone(), vals)
            })
            .collect();
        let on_sel = self.on_select_day;
        let chart_row = StackedBarChart::new(
            format!("{}-chart", self.key),
            "Daily token usage",
            series,
            bars,
        )
        .height(96.0)
        .show_legend(false)
        .show_totals(false)
        .active(Some(self.selected_day))
        .on_select(move |s, a, di| {
            if let Some(ref cb) = on_sel {
                cb(s, a, di);
            }
        })
        .build(cx);

        let day_footer = self.days.get(self.selected_day).map_or_else(row, |d| {
            let day_k: f32 = d
                .thousands_by_model
                .iter()
                .enumerate()
                .filter(|(mi, _)| self.enabled.get(*mi).copied().unwrap_or(true))
                .map(|(_, &v)| v)
                .sum::<f32>()
                // The sum of nothing is a negative zero.
                + 0.0;
            let day_usd: f32 = d
                .thousands_by_model
                .iter()
                .enumerate()
                .filter(|(mi, _)| self.enabled.get(*mi).copied().unwrap_or(true))
                .map(|(mi, &v)| {
                    self.models
                        .get(mi)
                        .map_or(0.0, |m| (v / 1000.0) * m.usd_per_m)
                })
                .sum::<f32>()
                + 0.0;
            row()
                .w_full()
                .align(Align::Center)
                .gap(12.0)
                .child(
                    text(format!("{} breakdown", d.day))
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                )
                .child(
                    text(format!("{day_k:.0}k tokens"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                )
                .child(el().grow(1.0))
                .child(
                    text(format!("${day_usd:.2}"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
        });

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Token usage chart")
                .w_full()
                .pad(t.spacing.s4)
                .gap(12.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(12.0)
                        .child(
                            col()
                                .gap(2.0)
                                .grow(1.0)
                                .child(
                                    text(total_label)
                                        .family(Family::Mono)
                                        .font_size(t.text.md.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong),
                                )
                                .child(
                                    text(format!("Estimated spend ${total_usd:.2}"))
                                        .font_size(t.text.xs.size)
                                        .color(c.text_muted),
                                ),
                        )
                        .child(pills),
                )
                .child(chart_row)
                .child(Divider::horizontal().build(cx))
                .child(day_footer),
        )
    }
}

// ---------------------------------------------------------------------------
// 5. NotificationStack (Layered Alert Deck)
// ---------------------------------------------------------------------------

/// One alert item inside a [`NotificationStack`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackAlert {
    /// Stable alert id.
    pub id: String,
    /// Alert title.
    pub title: String,
    /// Concise detail line.
    pub body: String,
    /// Relative timestamp (e.g. `"Just now"`, `"3m ago"`).
    pub time: String,
    /// Semantic tone.
    pub tone: Tone,
}

impl StackAlert {
    /// Creates a stack alert item.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
        time: impl Into<String>,
        tone: Tone,
    ) -> StackAlert {
        StackAlert {
            id: id.into(),
            title: title.into(),
            body: body.into(),
            time: time.into(),
            tone,
        }
    }
}

/// Depth-layered notification deck that stacks
/// pending alerts into stepped peek layers when collapsed and fans them out smoothly on expand.
pub struct NotificationStack<S> {
    key: Key,
    alerts: Vec<StackAlert>,
    expanded: bool,
    empty_text: String,
    header_action: Option<(String, Option<Builtin>, Action<S>)>,
    on_toggle: Option<Action<S>>,
    on_dismiss: Option<Handler<S, String>>,
}

impl<S: 'static> NotificationStack<S> {
    /// Creates a notification stack.
    pub fn new(
        key: impl Into<Key>,
        alerts: impl IntoIterator<Item = StackAlert>,
        expanded: bool,
    ) -> NotificationStack<S> {
        NotificationStack {
            key: key.into(),
            alerts: alerts.into_iter().collect(),
            expanded,
            empty_text: "No active alerts.".into(),
            header_action: None,
            on_toggle: None,
            on_dismiss: None,
        }
    }

    /// Sets the message displayed when `alerts` is empty.
    pub fn empty_text(mut self, message: impl Into<String>) -> Self {
        self.empty_text = message.into();
        self
    }

    /// Adds an optional header action button beside the expand/collapse toggle.
    pub fn header_action(
        mut self,
        label: impl Into<String>,
        glyph: Option<Builtin>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.header_action = Some((label.into(), glyph, Rc::new(f)));
        self
    }

    /// Called when expanding or collapsing the stack.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called with an alert id when dismissed.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds the notification stack element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let count = self.alerts.len();

        let mut toggle_btn = Button::new(
            format!("{}-tog", self.key),
            if self.expanded { "Collapse" } else { "Expand" },
        )
        .variant(ButtonVariant::Outline)
        .size(ButtonSize::Compact)
        .trailing_icon(if self.expanded {
            Builtin::ChevronUp
        } else {
            Builtin::ChevronDown
        });
        if let Some(cb) = self.on_toggle.clone() {
            toggle_btn = toggle_btn.on_press(move |s, a| cb(s, a));
        }
        let toggle_btn = toggle_btn.build(cx).label(if self.expanded {
            "Collapse notifications"
        } else {
            "Expand notifications"
        });

        let action_btn = self.header_action.map(|(label, glyph, cb)| {
            let mut btn = Button::new(format!("{}-action", self.key), label)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Compact)
                .on_press(move |s, a| cb(s, a));
            if let Some(g) = glyph {
                btn = btn.icon(g);
            }
            btn.build(cx)
        });

        let render_alert = |item: &StackAlert, allow_dismiss: bool| {
            let glyph = match item.tone {
                Tone::Success => Builtin::CircleCheck,
                Tone::Warning => Builtin::Warning,
                Tone::Danger => Builtin::CircleAlert,
                Tone::Accent | Tone::Neutral => Builtin::Inbox,
            };
            let id_owned = item.id.clone();
            let mut dismiss = IconButton::new(
                format!("{}-x-{}", self.key, item.id),
                format!("Dismiss {}", item.title),
                Builtin::Close,
            )
            .size(ButtonSize::XSmall)
            .tone(Tone::Neutral);
            if let Some(cb) = self.on_dismiss.clone() {
                dismiss = dismiss.on_press(move |s, a| cb(s, a, id_owned.clone()));
            }
            let dismiss = dismiss.build(cx);
            let mut card = row()
                .w_full()
                .pad_xy(12.0, 10.0)
                .gap(10.0)
                .align(Align::Center)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(icon(glyph).size(16.0).color(tone_color(t, item.tone)).el())
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            row()
                                .w_full()
                                .align(Align::Center)
                                .gap(8.0)
                                .child(
                                    text(item.title.clone())
                                        .font_size(t.text.xs.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong)
                                        .grow(1.0),
                                )
                                .child(
                                    text(item.time.clone())
                                        .font_size(t.text.xs.size)
                                        .color(c.text_muted),
                                ),
                        )
                        .child(
                            text(item.body.clone())
                                .font_size(t.text.xs.size)
                                .color(c.text_body),
                        ),
                );
            if allow_dismiss {
                card = card.child(dismiss);
            }
            card
        };

        let body = if self.alerts.is_empty() {
            row()
                .w_full()
                .pad_xy(12.0, 18.0)
                .center()
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(
                    text(self.empty_text)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                )
        } else {
            // The same keyed cards in both states, so expanding fans them out of the deck and
            // collapsing gathers them back, each gliding from where it is drawn. Collapsed, the
            // newest is in front and the next two show an edge below it, each a step smaller;
            // the rest are not built until the deck opens.
            const STEP: f32 = 6.0;
            let peeks = if self.expanded {
                0.0
            } else {
                (count - 1).min(2) as f32 * STEP
            };
            let mut list = col()
                .w_full()
                .gap(if self.expanded { 6.0 } else { 0.0 })
                .pad_edges(weft::Edges {
                    bottom: peeks,
                    ..Default::default()
                });
            let shown = if self.expanded { count } else { count.min(3) };
            for (i, item) in self.alerts.iter().take(shown).enumerate() {
                let card = render_alert(item, self.expanded || i == 0)
                    .key(format!("{}-card-{}", self.key, item.id))
                    .z_index((count - i) as i32)
                    .enter(notice_enter(t, -STEP))
                    .exit(notice_exit(t, -STEP))
                    // The cards glide on the motion the clipping wrap eases its height on, so
                    // a gathering deck is never cut off by a wrap that got there first.
                    .animate(expand_spring());
                list = list.child(if self.expanded || i == 0 {
                    card
                } else {
                    let depth = i as f32;
                    let dy = STEP * depth;
                    card.absolute()
                        .start(0.0)
                        .end(0.0)
                        .top(dy)
                        .bottom(peeks - dy)
                        .clip()
                        .scale(1.0 - 0.04 * depth)
                });
            }
            list
        };

        let body = crate::look::eased_height(
            col()
                .key(format!("{}-stack-wrap", self.key))
                .w_full()
                .clip(),
        )
        .child(body);

        let mut header = row().w_full().align(Align::Center).gap(8.0).child(
            text(if count == 1 {
                "1 active alert".to_string()
            } else {
                format!("{count} active alerts")
            })
            .font_size(t.text.sm.size)
            .weight(t.text.weight.medium)
            .color(c.text_strong)
            .grow(1.0),
        );
        if let Some(btn) = action_btn {
            header = header.child(btn);
        }
        header = header.child(toggle_btn);

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Notification stack")
                .w_full()
                .pad(t.spacing.s4)
                .gap(10.0)
                .child(header)
                .child(body),
        )
    }
}

// ---------------------------------------------------------------------------
// 6. SectionPreview (Responsive Section Stage)
// ---------------------------------------------------------------------------

/// Interactive section preset shown inside [`SectionPreview`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionKind {
    /// Editorial portfolio opener with primary action and project index.
    PortfolioOpener,
    /// Asymmetric split with native GPU geometric composition.
    EditorialSplit,
    /// High-contrast typographic 404 stage.
    Interactive404,
    /// Interactive 3-chapter scroll story stage.
    ScrollChapter,
}

impl SectionKind {
    /// All section kinds in display order.
    pub const ALL: [SectionKind; 4] = [
        SectionKind::PortfolioOpener,
        SectionKind::EditorialSplit,
        SectionKind::Interactive404,
        SectionKind::ScrollChapter,
    ];

    /// Human-readable tab label.
    pub fn label(self) -> &'static str {
        match self {
            SectionKind::PortfolioOpener => "Portfolio opener",
            SectionKind::EditorialSplit => "Editorial split",
            SectionKind::Interactive404 => "Interactive 404",
            SectionKind::ScrollChapter => "Scroll chapter",
        }
    }
}

/// Responsive breakpoint width preset for [`SectionPreview`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewportPreset {
    /// Full desktop container width.
    Desktop,
    /// Narrower tablet container (`560 px`).
    Tablet,
    /// Compact mobile column (`340 px`).
    Mobile,
}

impl ViewportPreset {
    /// All viewport presets in order.
    pub const ALL: [ViewportPreset; 3] = [
        ViewportPreset::Desktop,
        ViewportPreset::Tablet,
        ViewportPreset::Mobile,
    ];

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            ViewportPreset::Desktop => "Desktop",
            ViewportPreset::Tablet => "Tablet",
            ViewportPreset::Mobile => "Mobile",
        }
    }

    /// Stage width in logical pixels (or `None` for full width).
    pub fn stage_width(self) -> Option<f32> {
        match self {
            ViewportPreset::Desktop => None,
            ViewportPreset::Tablet => Some(560.0),
            ViewportPreset::Mobile => Some(340.0),
        }
    }
}

/// Live responsive section stage with Desktop / Tablet / Mobile viewport switching and
/// interactive section presets built cleanly without fake OS chrome or card-in-card nesting.
pub struct SectionPreview<S> {
    key: Key,
    section: SectionKind,
    viewport: ViewportPreset,
    chapter: usize,
    on_section: Option<Handler<S, SectionKind>>,
    on_viewport: Option<Handler<S, ViewportPreset>>,
    on_chapter: Option<Handler<S, usize>>,
    on_action: Option<Handler<S, String>>,
}

impl<S: 'static> SectionPreview<S> {
    /// Creates an interactive section preview stage.
    pub fn new(
        key: impl Into<Key>,
        section: SectionKind,
        viewport: ViewportPreset,
    ) -> SectionPreview<S> {
        SectionPreview {
            key: key.into(),
            section,
            viewport,
            chapter: 0,
            on_section: None,
            on_viewport: None,
            on_chapter: None,
            on_action: None,
        }
    }

    /// Sets the active chapter index (`0..3`) for [`SectionKind::ScrollChapter`].
    pub fn chapter(mut self, idx: usize) -> Self {
        self.chapter = idx.min(2);
        self
    }

    /// Called when the user switches section preset.
    pub fn on_section(mut self, f: impl Fn(&mut S, &mut Act, SectionKind) + 'static) -> Self {
        self.on_section = Some(Rc::new(f));
        self
    }

    /// Called when the user switches responsive viewport preset.
    pub fn on_viewport(mut self, f: impl Fn(&mut S, &mut Act, ViewportPreset) + 'static) -> Self {
        self.on_viewport = Some(Rc::new(f));
        self
    }

    /// Called when the user selects a scroll chapter.
    pub fn on_chapter(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_chapter = Some(Rc::new(f));
        self
    }

    /// Called when a primary action inside the preview section is clicked.
    pub fn on_action(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// Builds the interactive section preview element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        // The words of a section beside its list need more than a phone does.
        let narrow = is_under(cx, 620.0);
        // And its two switches on a line still more, or their words are cut.
        let stacked = is_under(cx, 760.0);
        let compact = narrow || self.viewport == ViewportPreset::Mobile;
        // What stands beside the words on a wide stage and under or over them on a compact one.
        let side = |part: El<S>, wide: f32| {
            if narrow {
                part.w_full()
            } else {
                part.w(if compact { 280.0 } else { wide }).shrink(0.0)
            }
        };

        let mut sec_track = SegmentTrack::new(format!("{}-sections", self.key), "Section preset")
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(SectionKind::ALL.iter().position(|&k| k == self.section));
        for kind in SectionKind::ALL {
            sec_track = sec_track.segment(Segment::new(kind.label()));
        }
        let sec_tabs = sec_track.build_with(cx, |i, cell| {
            let kind = SectionKind::ALL[i];
            let mut cell = cell
                .key(format!("{}-sec-{kind:?}", self.key))
                .role(Role::Tab)
                .label(kind.label())
                .selected(kind == self.section)
                .focusable();
            if let Some(cb) = self.on_section.clone() {
                cell = cell.on_press_with(move |s, a| cb(s, a, kind));
            }
            cell
        });

        let mut vp_track = SegmentTrack::new(format!("{}-viewports", self.key), "Viewport")
            .role(Role::Group)
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(ViewportPreset::ALL.iter().position(|&v| v == self.viewport));
        for vp in ViewportPreset::ALL {
            vp_track = vp_track.segment(Segment::new(vp.label()));
        }
        let vp_bar = vp_track.build_with(cx, |i, cell| {
            let vp = ViewportPreset::ALL[i];
            let mut cell = cell
                .key(format!("{}-vp-{vp:?}", self.key))
                .role(Role::Button)
                .label(vp.label())
                .checked(vp == self.viewport)
                .focusable();
            if let Some(cb) = self.on_viewport.clone() {
                cell = cell.on_press_with(move |s, a| cb(s, a, vp));
            }
            cell
        });

        let primary_cta = |id_suffix: &str, label: &str, action_msg: &'static str| {
            let mut btn = Button::new(format!("{}-{id_suffix}", self.key), label);
            if let Some(cb) = self.on_action.clone() {
                btn = btn.on_press(move |s, a| cb(s, a, action_msg.to_string()));
            }
            btn.build(cx)
        };

        let stage_inner = match self.section {
            SectionKind::PortfolioOpener => {
                let left = col()
                    .grow(1.0)
                    .gap(10.0)
                    .child(
                        text("Interfaces built for 120 Hz hardware.")
                            .role(Role::Heading)
                            .font_size(if compact { t.text.lg.size } else { t.text.xl.size })
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text("Direct GPU paths, spring-driven transitions, and strict token discipline across macOS and Linux.")
                            .font_size(t.text.sm.size)
                            .color(c.text_body),
                    )
                    .child(
                        row_or_wrap(narrow)
                            .gap(12.0)
                            .align(Align::Center)
                            .child(primary_cta("open-work", "View case study", "Opened case study"))
                            .child(
                                text("Read architecture notes")
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_muted),
                            ),
                    );

                let index_list = side(col(), 210.0)
                    .gap(0.0)
                    .child(index_row(t, "01", "Weft renderer", "2026"))
                    .child(Divider::horizontal().build(cx))
                    .child(index_row(t, "02", "Vector icon atlas", "2026"))
                    .child(Divider::horizontal().build(cx))
                    .child(index_row(t, "03", "Spring scheduler", "2025"));

                if compact {
                    col().w_full().gap(16.0).child(left).child(index_list)
                } else {
                    row()
                        .w_full()
                        .gap(24.0)
                        .align(Align::Center)
                        .child(left)
                        .child(index_list)
                }
            }
            SectionKind::EditorialSplit => {
                let aw = if narrow {
                    // The window less the padding of a page, this card and its stage.
                    (cx.size().0 - 168.0).clamp(160.0, 280.0)
                } else if compact {
                    280.0
                } else {
                    250.0
                };
                let ah = 136.0_f32;
                let aview = Rect::new(0.0, 0.0, aw, ah);
                let mut wave_a = Path::new();
                let mut wave_b = Path::new();
                for i in 0..=40 {
                    let frac = i as f32 / 40.0;
                    let x = 12.0 + frac * (aw - 24.0);
                    let ya = ah * 0.5 + (frac * TAU * 1.5).sin() * 28.0;
                    let yb = ah * 0.5 + (frac * TAU * 1.5 + 1.1).sin() * 20.0;
                    if i == 0 {
                        wave_a.move_to(Point::new(x, ya));
                        wave_b.move_to(Point::new(x, yb));
                    } else {
                        wave_a.line_to(Point::new(x, ya));
                        wave_b.line_to(Point::new(x, yb));
                    }
                }
                let art = el()
                    .size(aw, ah)
                    .shrink(0.0)
                    .radius(t.radii.medium)
                    .fill(c.page)
                    .border(1.0, c.line)
                    .child(
                        path(wave_b)
                            .view_box(aview)
                            .path_stroke(c.line_strong, 1.5)
                            .stroke_cap(Cap::Round)
                            .size(aw, ah)
                            .absolute()
                            .left(0.0)
                            .top(0.0),
                    )
                    .child(
                        path(wave_a)
                            .view_box(aview)
                            .path_stroke(c.accent, 2.2)
                            .stroke_cap(Cap::Round)
                            .size(aw, ah)
                            .absolute()
                            .left(0.0)
                            .top(0.0),
                    );

                let copy = col()
                    .grow(1.0)
                    .gap(8.0)
                    .child(
                        text("Critically damped motion curves")
                            .role(Role::Heading)
                            .font_size(if compact { t.text.lg.size } else { t.text.xl.size })
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text("Interruptible velocity-preserving springs settle smoothly without overshoot or layout jitter.")
                            .font_size(t.text.sm.size)
                            .color(c.text_body),
                    )
                    .child(primary_cta(
                        "inspect-curve",
                        "Inspect curve",
                        "Inspected spring curve",
                    ));

                if compact {
                    col().w_full().gap(14.0).child(art).child(copy)
                } else {
                    row()
                        .w_full()
                        .gap(20.0)
                        .align(Align::Center)
                        .child(art)
                        .child(copy)
                }
            }
            SectionKind::Interactive404 => col()
                .w_full()
                .gap(10.0)
                .align(Align::Center)
                .child(
                    text("404")
                        .family(Family::Mono)
                        .font_size(t.text.xl.size * if compact { 1.5 } else { 2.0 })
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text("This route moved or no longer exists in the workspace.")
                        .font_size(t.text.sm.size)
                        .color(c.text_body)
                        .text_align(TextAlign::Center),
                )
                .child(primary_cta(
                    "go-home",
                    "Return to overview",
                    "Returned to overview",
                )),
            SectionKind::ScrollChapter => {
                let chapters = [
                    (
                        "01",
                        "Taffy layout pass",
                        "Flex and grid geometry resolves in under 0.4 ms with zero heap thrash.",
                    ),
                    (
                        "02",
                        "Metal vector shaders",
                        "Rounded quads, arcs, and multi-stop gradients batch into a single pass.",
                    ),
                    (
                        "03",
                        "Zero-idle scheduler",
                        "Static screens consume 0% CPU until input or spring motion arrives.",
                    ),
                ];
                let mut rails = side(col(), 220.0).gap(4.0);
                for (idx, (num, title, _)) in chapters.iter().enumerate() {
                    let mut ch_btn =
                        Button::new(format!("{}-ch-{idx}", self.key), format!("{num}  {title}"))
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Small)
                            .selected(idx == self.chapter);
                    if let Some(cb) = self.on_chapter.clone() {
                        ch_btn = ch_btn.on_press(move |s, a| cb(s, a, idx));
                    }
                    rails = rails.child(
                        ch_btn
                            .build(cx)
                            .label(format!("Chapter {title}"))
                            .w_full()
                            .justify(Justify::Start),
                    );
                }

                let (num, title, desc) = chapters[self.chapter];
                let detail = col()
                    .grow(1.0)
                    .gap(8.0)
                    .child(
                        text(format!("Chapter {num}"))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        text(title)
                            .role(Role::Heading)
                            .font_size(if compact {
                                t.text.lg.size
                            } else {
                                t.text.xl.size
                            })
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(desc).font_size(t.text.sm.size).color(c.text_body));

                if compact {
                    col().w_full().gap(14.0).child(rails).child(detail)
                } else {
                    row()
                        .w_full()
                        .gap(20.0)
                        .align(Align::Center)
                        .child(rails)
                        .child(detail)
                }
            }
        };

        let sections_key = format!("{}-sections-strip", self.key);
        let mut frame = col()
            .pad(t.spacing.s5)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
            .animate(expand_spring())
            .child(stage_inner);
        frame = match self.viewport.stage_width() {
            Some(w) if stacked => frame.w_full().max_w(w),
            Some(w) => frame.w(w).shrink(0.0),
            None => frame.w_full(),
        };

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Region)
                .label("Interactive section preview")
                .w_full()
                .pad(t.spacing.s4)
                .gap(12.0)
                .child(
                    row_or_col(stacked)
                        .w_full()
                        .align(if stacked { Align::Start } else { Align::Center })
                        .gap(10.0)
                        .child(scrolled_if(stacked, sections_key, sec_tabs))
                        .child(vp_bar),
                )
                .child(row().w_full().center().child(frame)),
        )
    }
}

fn index_row<S: 'static>(t: &weft::Theme, num: &str, title: &str, year: &str) -> El<S> {
    let c = &t.colors;
    row()
        .w_full()
        .pad_xy(0.0, 8.0)
        .gap(10.0)
        .align(Align::Center)
        .child(
            text(num)
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
        )
        .child(
            text(title)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong)
                .grow(1.0),
        )
        .child(
            text(year)
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_clamps_and_snaps_center_detent() {
        assert_eq!(clamp_rotation(90.0), 45.0);
        assert_eq!(clamp_rotation(-80.0), -45.0);
        assert_eq!(clamp_rotation(0.4), 0.0);
        assert_eq!(clamp_rotation(-0.5), 0.0);
        assert_eq!(clamp_rotation(12.5), 12.5);
    }

    #[test]
    fn health_uptime_and_p95_compute_accurately() {
        let checks = vec![
            HealthCheck::new("5m", 12, 200, HealthState::Healthy),
            HealthCheck::new("4m", 18, 200, HealthState::Healthy),
            HealthCheck::new("3m", 24, 200, HealthState::Healthy),
            HealthCheck::new("2m", 95, 429, HealthState::Degraded),
            HealthCheck::new("1m", 320, 503, HealthState::Outage),
        ];
        assert!((uptime_pct(&checks) - 80.0).abs() < 0.01);
        assert_eq!(p95_latency(&checks), 320);
        assert_eq!(uptime_pct(&[]), 100.0);
        assert_eq!(p95_latency(&[]), 0);
    }

    #[test]
    fn filtered_token_totals_respect_model_mask() {
        let models = vec![
            TokenModel::new("Pro", Tone::Accent, 3.0),
            TokenModel::new("Flash", Tone::Success, 0.5),
        ];
        let days = vec![
            TokenDay::new("Mon", vec![500.0, 1000.0]),
            TokenDay::new("Tue", vec![500.0, 1000.0]),
        ];
        let (all_k, all_usd) = filtered_token_totals(&models, &days, &[true, true]);
        assert!((all_k - 3000.0).abs() < 0.01);
        assert!((all_usd - 4.0).abs() < 0.01);

        let (flash_k, flash_usd) = filtered_token_totals(&models, &days, &[false, true]);
        assert!((flash_k - 2000.0).abs() < 0.01);
        assert!((flash_usd - 1.0).abs() < 0.01);
    }

    #[test]
    fn petal_endpoint_maps_cardinal_angles() {
        let top = petal_endpoint(100.0, 100.0, 50.0, -FRAC_PI_2);
        assert!((top.x - 100.0).abs() < 0.01);
        assert!((top.y - 50.0).abs() < 0.01);
    }

    #[test]
    fn viewport_preset_widths_match_breakpoints() {
        assert_eq!(ViewportPreset::Desktop.stage_width(), None);
        assert_eq!(ViewportPreset::Tablet.stage_width(), Some(560.0));
        assert_eq!(ViewportPreset::Mobile.stage_width(), Some(340.0));
    }

    #[test]
    fn clamp_rotation_guards_non_finite_inputs() {
        assert_eq!(clamp_rotation(f32::NAN), 0.0);
        assert_eq!(clamp_rotation(f32::INFINITY), 0.0);
        assert_eq!(clamp_rotation(f32::NEG_INFINITY), 0.0);
        assert_eq!(clamp_rotation(0.5), 0.0);
        assert_eq!(clamp_rotation(90.0), 45.0);
        assert_eq!(clamp_rotation(-90.0), -45.0);
    }
}
