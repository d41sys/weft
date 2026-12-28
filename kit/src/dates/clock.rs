//! [`Clock`], an analog face, and [`ClockPicker`], a dial that chooses the hour and then the
//! minute.

use std::rc::Rc;

use weft::motion::Motion;
use weft::{
    Act, Adjust, Align, Color, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Path, Point, Rect,
    Role, col, el, path, row, text,
};

use crate::button::ButtonSize;
use crate::choice::Tone;
use crate::look::{
    Handler, Inset, Press, Pressing, Travel, hover, pop_spring, pressable, quick, scaled,
    selection_mark, slip_spring, switch_in, tone_ink,
};
use crate::segmented::Segmented;
use crate::time_field::TimeValue;

/// The point `r` from `(cx, cy)` at `degrees` clockwise from twelve o'clock.
fn polar(center: f32, r: f32, degrees: f32) -> (f32, f32) {
    let a = degrees.to_radians();
    (center + r * a.sin(), center - r * a.cos())
}

/// A hand: a bar from the middle of a face `d` wide, `length` out and `tail` back, turned to
/// `angle`.
fn hand<S>(d: f32, angle: f32, width: f32, length: f32, tail: f32, color: Color) -> El<S> {
    el().absolute()
        .left(0.0)
        .top(0.0)
        .size(d, d)
        .rotate(angle)
        .child(
            el().absolute()
                .left((d - width) / 2.0)
                .top(d / 2.0 - length)
                .size(width, length + tail)
                .radius(width / 2.0)
                .fill(color),
        )
}

/// An analog clock showing the time the app gives it. Give it a new time and the hands move
/// there: the second hand ticks with a small spring, or with [`smooth`](Self::smooth) glides
/// there over the second between two ticks, on the renderer's clock.
pub struct Clock {
    key: Key,
    label: String,
    time: TimeValue,
    size: f32,
    seconds: bool,
    smooth: bool,
}

impl Clock {
    /// A clock named `label` showing `time`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, time: TimeValue) -> Clock {
        Clock {
            key: key.into(),
            label: label.into(),
            time,
            size: 128.0,
            seconds: true,
            smooth: false,
        }
    }

    /// The width of the face in px (default `128`, held to `32..=480`). Hour numbers show from
    /// `112`.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(32.0, 480.0);
        }
        self
    }

    /// Shows the second hand (the default) or not.
    pub fn seconds(mut self, on: bool) -> Self {
        self.seconds = on;
        self
    }

    /// The second hand glides instead of ticking.
    pub fn smooth(mut self, on: bool) -> Self {
        self.smooth = on;
        self
    }

    /// Builds the face.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let d = self.size;
        let mid = d / 2.0;
        let TimeValue {
            hour,
            minute,
            second,
        } = self.time;
        let key = self.key.as_str().to_owned();
        // Angles only grow through half a day, so a hand never runs back over 59 to 0; a new
        // half day is a new hand, which is put in place without moving.
        let half = u32::from(hour / 12);
        let seconds = (u32::from(hour % 12) * 60 + u32::from(minute)) * 60 + u32::from(second);
        let secs = seconds as f32;

        let mut major = Path::new();
        let mut minor = Path::new();
        for i in 0..60 {
            let big = i % 5 == 0;
            if !big && d < 96.0 {
                continue;
            }
            let (ticks, len) = if big {
                (&mut major, d * 0.07)
            } else {
                (&mut minor, d * 0.035)
            };
            let angle = i as f32 * 6.0;
            let (x, y) = polar(mid, mid - d * 0.05, angle);
            ticks.move_to(Point::new(x, y));
            let (x, y) = polar(mid, mid - d * 0.05 - len, angle);
            ticks.line_to(Point::new(x, y));
        }
        let view = Rect::new(0.0, 0.0, d, d);
        let marks = |p: Path, color: Color, width: f32| {
            path(p)
                .view_box(view)
                .size(d, d)
                .absolute()
                .left(0.0)
                .top(0.0)
                .path_stroke(color, width)
                .stroke_cap(weft::Cap::Round)
        };
        let mut face = el()
            .key(self.key)
            .role(Role::Image)
            .label(self.label)
            .value_text(format!("{hour:02}:{minute:02}"))
            .size(d, d)
            .shrink(0.0)
            .radius(mid)
            .fill(c.raised)
            .border(1.0, c.line_strong)
            // A face is read one way in any language.
            .dir(weft::Direction::Ltr)
            .child(marks(major, c.text_muted, (d * 0.014).max(1.0)))
            .child(marks(minor, c.line_strong, (d * 0.008).max(0.75)));
        if d >= 112.0 {
            let box_w = d * 0.16;
            for h in 1..=12u8 {
                let (x, y) = polar(mid, mid - d * 0.21, f32::from(h) * 30.0);
                face = face.child(
                    el().absolute()
                        .left(x - box_w / 2.0)
                        .top(y - box_w / 2.0)
                        .size(box_w, box_w)
                        .center()
                        .align(Align::Center)
                        .child(
                            text(h.to_string())
                                .font_size((d * 0.085).max(8.0))
                                .weight(t.text.weight.medium)
                                .color(c.text_strong)
                                .tabular_nums()
                                .a11y_hidden(true),
                        ),
                );
            }
        }
        let settle = slip_spring();
        face = face
            .child(
                hand(
                    d,
                    secs / 120.0,
                    (d * 0.04).max(2.0),
                    d * 0.25,
                    0.0,
                    c.text_strong,
                )
                .key(format!("{key}:hour:{half}"))
                .animate(settle),
            )
            .child(
                hand(
                    d,
                    secs / 10.0,
                    (d * 0.028).max(1.5),
                    d * 0.37,
                    0.0,
                    c.text_strong,
                )
                .key(format!("{key}:minute:{half}"))
                .animate(settle),
            );
        if self.seconds {
            face = face.child(
                hand(
                    d,
                    secs * 6.0,
                    (d * 0.012).max(1.0),
                    d * 0.4,
                    d * 0.09,
                    c.accent,
                )
                .key(format!("{key}:second:{half}"))
                .animate(if self.smooth {
                    Motion::linear(1.0)
                } else {
                    pop_spring()
                }),
            );
        }
        let pin = (d * 0.06).max(4.0);
        face.child(
            el().absolute()
                .left(mid - pin / 2.0)
                .top(mid - pin / 2.0)
                .size(pin, pin)
                .radius(pin / 2.0)
                .fill(c.accent),
        )
    }
}

/// Which part of a time a [`ClockPicker`] is choosing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClockStage {
    /// The hour.
    #[default]
    Hour,
    /// The minute.
    Minute,
}

/// What a [`ClockPicker`] keeps: the time, the part being chosen, and where the hand is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClockModel {
    time: TimeValue,
    stage: ClockStage,
    angle: f32,
}

impl ClockModel {
    /// Holding `time`, choosing the hour.
    pub fn new(time: TimeValue) -> ClockModel {
        ClockModel {
            time,
            stage: ClockStage::Hour,
            angle: f32::from(time.hour % 12) * 30.0,
        }
    }

    /// The time.
    pub fn time(&self) -> TimeValue {
        self.time
    }

    /// The part being chosen.
    pub fn stage(&self) -> ClockStage {
        self.stage
    }

    /// Chooses the hour or the minute.
    pub fn set_stage(&mut self, stage: ClockStage) {
        self.stage = stage;
        self.turn();
    }

    /// Sets the time.
    pub fn set(&mut self, time: TimeValue) {
        self.time = time;
        self.turn();
    }

    /// Turns the hand to the part chosen, the short way round.
    fn turn(&mut self) {
        let want = match self.stage {
            ClockStage::Hour => f32::from(self.time.hour % 12) * 30.0,
            ClockStage::Minute => f32::from(self.time.minute) * 6.0,
        };
        self.angle += (want - self.angle + 180.0).rem_euclid(360.0) - 180.0;
    }
}

/// The names a [`ClockPicker`] gives its two parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockPickerLabels {
    /// The hour.
    pub hour: String,
    /// The minute.
    pub minute: String,
}

impl ClockPickerLabels {
    /// These names.
    pub fn new(hour: impl Into<String>, minute: impl Into<String>) -> ClockPickerLabels {
        ClockPickerLabels {
            hour: hour.into(),
            minute: minute.into(),
        }
    }
}

const DIAL: f32 = 232.0;
const OUTER: f32 = 94.0;
const INNER: f32 = 60.0;

/// The hour or minute under `(x, y)` of a dial `d` wide: the nearest of twelve hours (on the
/// inner ring of a 24 hour dial when the point is near the middle), or the nearest minute that
/// `step` allows.
fn dial_value(
    time: TimeValue,
    stage: ClockStage,
    (x, y): (f32, f32),
    d: f32,
    twelve: bool,
    step: u8,
) -> TimeValue {
    let (dx, dy) = (x - d / 2.0, y - d / 2.0);
    if !dx.is_finite() || !dy.is_finite() || (dx == 0.0 && dy == 0.0) {
        return time;
    }
    let degrees = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
    match stage {
        ClockStage::Hour => {
            let at = (degrees / 30.0).round() as u8 % 12;
            let hour = if twelve {
                at + if time.hour >= 12 { 12 } else { 0 }
            } else if dx.hypot(dy) < d * (OUTER + INNER) / (2.0 * DIAL) {
                // The inner ring: 00 at the top, then 13 to 23.
                if at == 0 { 0 } else { at + 12 }
            } else if at == 0 {
                12
            } else {
                at
            };
            TimeValue::new(hour, time.minute, 0)
        }
        ClockStage::Minute => {
            let step = f32::from(step.max(1));
            let at = ((degrees / 6.0 / step).round() * step) as u32 % 60;
            TimeValue::new(time.hour, at as u8, 0)
        }
    }
}

/// A time chosen on a dial: the hour first, then the minute, with the digits above to go back
/// to either. Press or drag on the dial; letting go of an hour moves on to the minutes. On a
/// 24 hour dial the afternoon hours are on an inner ring.
///
/// On the dial, Up and Right add one, Down and Left take one away, Home and End go to the
/// first and last, and Enter moves from the hour to the minute.
pub struct ClockPicker<S> {
    key: Key,
    label: String,
    model: ClockModel,
    get: fn(&mut S) -> &mut ClockModel,
    labels: ClockPickerLabels,
    halves: Option<[String; 2]>,
    step: u8,
    on_change: Option<Handler<S, TimeValue>>,
}

impl<S: 'static> ClockPicker<S> {
    /// A 24 hour dial over `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &ClockModel,
        get: fn(&mut S) -> &mut ClockModel,
        labels: &ClockPickerLabels,
    ) -> ClockPicker<S> {
        ClockPicker {
            key: key.into(),
            label: label.into(),
            model: *model,
            get,
            labels: labels.clone(),
            halves: None,
            step: 1,
            on_change: None,
        }
    }

    /// A twelve hour dial, with these words for before and after noon.
    pub fn twelve_hour(mut self, am: impl Into<String>, pm: impl Into<String>) -> Self {
        self.halves = Some([am.into(), pm.into()]);
        self
    }

    /// The minutes a drag or a key moves between (default `1`, held to `1..=30`).
    pub fn minute_step(mut self, step: u8) -> Self {
        self.step = step.clamp(1, 30);
        self
    }

    /// Called with each new time.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, TimeValue) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the digits and the dial.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let get = self.get;
        let ClockModel { time, stage, angle } = self.model;
        let twelve = self.halves.is_some();
        let step = self.step;
        let d = scaled(t, DIAL);
        let k = d / DIAL;
        let mid = d / 2.0;
        let app = self.on_change.clone();
        let set: Handler<S, TimeValue> = Rc::new(move |s, a, v| {
            let m = get(s);
            if v != m.time {
                m.set(v);
                if let Some(f) = &app {
                    f(s, a, v);
                }
            }
        });

        let shown_hour = if twelve {
            match time.hour % 12 {
                0 => 12,
                h => h,
            }
        } else {
            time.hour
        };
        // The digits are one field, the part being chosen on a raised cell that slides between
        // the two; the halves of the day are the kit's segments, stacked to the same height.
        let nest = Inset::of(t);
        let half_size = ButtonSize::Compact;
        let field_h = nest.frame(2.0 * nest.inner(half_size.resolved_height(t)) + 1.0);
        let dark = t.scheme.is_dark();
        let part = |part: ClockStage, name: &str, value: u8| {
            let on = stage == part;
            let id = match part {
                ClockStage::Hour => "hour",
                ClockStage::Minute => "minute",
            };
            let mut chip = row()
                .key(format!("{key}:{id}"))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(format!("{name} {value:02}"))
                .selected(on)
                .size(scaled(t, 58.0), nest.inner(field_h))
                .center()
                .align(Align::Center)
                .radius(nest.radius)
                .animate(quick(t))
                .hover_fill(if on { Color::TRANSPARENT } else { hover(t) });
            if on {
                chip = chip.z_index(-1).child(selection_mark(
                    format!("{key}:part"),
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .radius(nest.radius)
                        .fill(if dark { c.overlay } else { c.raised })
                        .border(1.0, if dark { c.line_strong } else { c.line })
                        .a11y_hidden(true),
                ));
            }
            let chip = chip
                .child(
                    text(format!("{value:02}"))
                        .font_size(t.text.xl.size)
                        .weight(t.text.weight.semibold)
                        .color(if on {
                            tone_ink(t, Tone::Accent)
                        } else {
                            c.text_muted
                        })
                        .tabular_nums()
                        .animate(quick(t))
                        .a11y_hidden(true),
                )
                .on_press_with(move |s, _| get(s).set_stage(part));
            pressable(t, chip, false)
        };
        let mut digits = row()
            .dir(weft::Direction::Ltr)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(
                row()
                    .h(field_h)
                    .align(Align::Center)
                    .pad(nest.pad(1.0))
                    .gap(nest.pad(1.0))
                    .radius(nest.outer())
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(part(ClockStage::Hour, &self.labels.hour, shown_hour))
                    .child(
                        text(":")
                            .font_size(t.text.xl.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_muted)
                            .a11y_hidden(true),
                    )
                    .child(part(ClockStage::Minute, &self.labels.minute, time.minute)),
            );
        if let Some(halves) = &self.halves {
            let set = Rc::clone(&set);
            digits = digits.child(
                Segmented::new(format!("{key}:half"), self.label.clone(), halves.clone())
                    .size(half_size)
                    .vertical(true)
                    .selected(Some(usize::from(time.hour >= 12)))
                    .on_select(move |s, a, i| {
                        let hour = time.hour % 12 + if i == 1 { 12 } else { 0 };
                        set(s, a, TimeValue::new(hour, time.minute, 0));
                    })
                    .build(cx)
                    .shrink(0.0),
            );
        }

        // The hand, to the ring the chosen number is on.
        let inner = !twelve && stage == ClockStage::Hour && (time.hour == 0 || time.hour > 12);
        let reach = k * if inner { INNER } else { OUTER };
        let knob = scaled(t, 32.0);
        // The hand is a sweep of light that fades behind it, not a line: a line to the outer
        // ring would strike through the number of the inner one.
        let swept = reach + knob / 2.0;
        let mut needle = el()
            .key(format!("{key}:hand"))
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(d, d)
            .rotate(angle)
            .animate(slip_spring())
            .child(
                el().absolute()
                    .left(mid - swept)
                    .top(mid - swept)
                    .size(swept * 2.0, swept * 2.0)
                    .radius(swept)
                    .conic_gradient([
                        (0.0, c.accent.with_alpha(0.0)),
                        (0.7, c.accent.with_alpha(0.0)),
                        (1.0, c.accent.with_alpha(if dark { 0.42 } else { 0.30 })),
                    ])
                    .animate(slip_spring()),
            )
            .child(
                el().key(format!("{key}:knob"))
                    .absolute()
                    .animate(slip_spring())
                    .left(mid - knob / 2.0)
                    .top(mid - reach - knob / 2.0)
                    .size(knob, knob)
                    .radius(knob / 2.0)
                    .fill(c.accent),
            );
        // A minute between two numbers shows a dot in the knob.
        if stage == ClockStage::Minute && time.minute % 5 != 0 {
            needle = needle.child(
                el().absolute()
                    .left(mid - 2.0)
                    .top(mid - reach - 2.0)
                    .size(4.0, 4.0)
                    .radius(2.0)
                    .fill(c.on_accent),
            );
        }

        let mut numbers = el().size(d, d);
        let mut number = |words: String, at: u8, radius: f32, on: bool, soft: bool| {
            let cell = scaled(t, 30.0);
            let (x, y) = polar(mid, radius * k, f32::from(at) * 30.0);
            let e = std::mem::replace(&mut numbers, el());
            numbers = e.child(
                el().key(format!("{key}:at:{words}"))
                    .absolute()
                    .left(x - cell / 2.0)
                    .top(y - cell / 2.0)
                    .size(cell, cell)
                    .center()
                    .align(Align::Center)
                    // The hand to the outer ring passes behind a number of the inner one.
                    .children((soft && !on).then(|| {
                        let disc = scaled(t, 22.0);
                        el().absolute()
                            .left((cell - disc) / 2.0)
                            .top((cell - disc) / 2.0)
                            .size(disc, disc)
                            .radius(disc / 2.0)
                            .fill(c.sunken)
                    }))
                    .child(
                        text(words)
                            .font_size(if soft { t.text.xs.size } else { t.text.sm.size })
                            .color(if on {
                                c.on_accent
                            } else if soft {
                                c.text_muted
                            } else {
                                c.text_strong
                            })
                            .tabular_nums()
                            .animate(quick(t))
                            .a11y_hidden(true),
                    ),
            );
        };
        for at in 0..12u8 {
            match stage {
                ClockStage::Hour => {
                    let outer = if at == 0 { 12 } else { at };
                    let on = shown_hour == outer && !inner;
                    number(outer.to_string(), at, OUTER, on, false);
                    if !twelve {
                        let h = if at == 0 { 0 } else { at + 12 };
                        number(format!("{h:02}"), at, INNER, time.hour == h, true);
                    }
                }
                ClockStage::Minute => {
                    let m = at * 5;
                    number(format!("{m:02}"), at, OUTER, time.minute == m, false);
                }
            }
        }
        let numbers = switch_in(
            format!("{key}:numbers:{}", stage == ClockStage::Minute),
            Travel::Zoom,
            t,
            numbers.absolute().left(0.0).top(0.0),
        );

        let (part_name, now, max) = match stage {
            ClockStage::Hour => (&self.labels.hour, time.hour, 23),
            ClockStage::Minute => (&self.labels.minute, time.minute, 59),
        };
        // One more or less of the part being chosen, round the dial.
        let nudge = move |v: TimeValue, by: i32| match stage {
            ClockStage::Hour => v.step_hour(by),
            ClockStage::Minute => v.step_minute(by * i32::from(step)),
        };
        let (drag_set, key_set, tool_set) = (Rc::clone(&set), Rc::clone(&set), set);
        let dial = el()
            .key(format!("{key}:dial"))
            .role(Role::Slider)
            .label(part_name.clone())
            .range(f64::from(now), 0.0, f64::from(max), 1.0)
            .value_text(format!("{:02}:{:02}", time.hour, time.minute))
            .size(d, d)
            .shrink(0.0)
            .radius(mid)
            .fill(c.sunken)
            .dir(weft::Direction::Ltr)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(weft::Cursor::Pointer)
            .child(needle)
            .child(
                el().absolute()
                    .left(mid - 3.0)
                    .top(mid - 3.0)
                    .size(6.0, 6.0)
                    .radius(3.0)
                    .fill(c.accent),
            )
            .child(numbers)
            .on_drag_with(move |s, a, ev: DragEvent| {
                let v = dial_value(get(s).time, stage, (ev.at.x, ev.at.y), d, twelve, step);
                drag_set(s, a, v);
                if ev.phase == DragPhase::End && stage == ClockStage::Hour {
                    get(s).set_stage(ClockStage::Minute);
                }
            })
            .on_key_with(move |s, a, ev: &KeyEvent| {
                let now = get(s).time;
                let to = match ev.key.as_str() {
                    "ArrowUp" | "ArrowRight" => nudge(now, 1),
                    "ArrowDown" | "ArrowLeft" => nudge(now, -1),
                    "Home" => match stage {
                        ClockStage::Hour => TimeValue::new(0, now.minute, 0),
                        ClockStage::Minute => TimeValue::new(now.hour, 0, 0),
                    },
                    "End" => match stage {
                        ClockStage::Hour => TimeValue::new(23, now.minute, 0),
                        ClockStage::Minute => TimeValue::new(now.hour, 59, 0),
                    },
                    "Enter" | "Space" | " " => {
                        get(s).set_stage(match stage {
                            ClockStage::Hour => ClockStage::Minute,
                            ClockStage::Minute => ClockStage::Hour,
                        });
                        return true;
                    }
                    _ => return false,
                };
                key_set(s, a, to);
                true
            })
            .on_adjust_with(move |s, a, adjust| {
                let now = get(s).time;
                let to = match adjust {
                    Adjust::Increment => nudge(now, 1),
                    Adjust::Decrement => nudge(now, -1),
                    Adjust::Set(v) => {
                        let v = v.clamp(0.0, f64::from(max)) as u8;
                        match stage {
                            ClockStage::Hour => TimeValue::new(v, now.minute, 0),
                            ClockStage::Minute => TimeValue::new(now.hour, v, 0),
                        }
                    }
                };
                tool_set(s, a, to);
            });

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .gap(t.spacing.s3)
            .align(Align::Center)
            .child(digits)
            .child(dial)
    }
}
