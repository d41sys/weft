//! A place on a scale: [`RankPicker`]'s score and [`MoodPicker`]'s face.

use std::rc::Rc;

use weft::{
    Act, Align, Color, ColorExt, Cursor, Cx, El, Justify, Key, KeyEvent, Path, Point, Rect, Role,
    col, el, path, row, text,
};

use crate::look::{
    Handler, Press, Pressing, Travel, hover, pressable, scaled, selection_mark, slip_spring,
    switch_in,
};
use crate::slider::{Slider, SliderEvent, SliderModel};

/// A score from 0 to a top (10 by default), with words at its two ends. It is a radio group:
/// the arrows, Home, End and the digits choose.
pub struct RankPicker<S> {
    key: Key,
    label: String,
    value: Option<u8>,
    max: u8,
    low: String,
    high: String,
    on_change: Option<Handler<S, u8>>,
}

impl<S: 'static> RankPicker<S> {
    /// A score named `label` ("How likely are you to recommend us?").
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: Option<u8>) -> RankPicker<S> {
        RankPicker {
            key: key.into(),
            label: label.into(),
            value,
            max: 10,
            low: String::new(),
            high: String::new(),
            on_change: None,
        }
    }

    /// The top of the scale, from 1 to 20.
    pub fn max(mut self, max: u8) -> Self {
        self.max = max.clamp(1, 20);
        self
    }

    /// The words under the low and the high end.
    pub fn ends(mut self, low: impl Into<String>, high: impl Into<String>) -> Self {
        self.low = low.into();
        self.high = high.into();
        self
    }

    /// Runs with the score that was chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, u8) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the scale.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let max = self.max;
        let value = self.value.filter(|&v| v <= max);
        let cell_key = {
            let key = key.clone();
            move |v: u8| format!("{key}:{v}")
        };
        // The chosen score before the focused one: a key chooses and then moves the focus,
        // which only an element that can take it when the view has run again gets.
        let at = value
            .or_else(|| (0..=max).find(|&v| cx.is_focused(&cell_key(v))))
            .unwrap_or(0);
        let mut line = row()
            .key(key.clone())
            .role(Role::RadioGroup)
            .label(self.label)
            .w_full()
            .gap(t.spacing.s1);
        if let Some(f) = &self.on_change {
            let (f, cell_key) = (Rc::clone(f), cell_key.clone());
            line = line.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.mods != weft::Mods::default() {
                    return false;
                }
                let up = at.saturating_add(1).min(max);
                let down = at.saturating_sub(1);
                let to = match ev.key.as_str() {
                    "ArrowRight" if a.rtl() => down,
                    "ArrowLeft" if a.rtl() => up,
                    "ArrowRight" | "ArrowUp" => up,
                    "ArrowLeft" | "ArrowDown" => down,
                    "Home" => 0,
                    "End" => max,
                    k => match k.parse::<u8>() {
                        Ok(v) if k.len() == 1 && v <= max => v,
                        _ => return false,
                    },
                };
                a.focus(cell_key(to));
                f(s, a, to);
                true
            });
        }
        for v in 0..=max {
            let on = value == Some(v);
            let mut cell = el()
                .key(cell_key(v))
                .role(Role::Radio)
                .label(v.to_string())
                .checked(on)
                .h(scaled(t, 36.0))
                .w(0.0)
                .grow(1.0)
                .min_w(24.0)
                .center()
                .radius(t.radii.medium)
                .border(1.0, if on { c.accent } else { c.line })
                .press(t, Press::Compact);
            if on {
                cell = cell.child(selection_mark(
                    format!("{key}:mark"),
                    el().key(format!("{key}:{v}:mark"))
                        .absolute()
                        .left(-1.0)
                        .top(-1.0)
                        .right(-1.0)
                        .bottom(-1.0)
                        .radius(t.radii.medium)
                        .fill(c.accent),
                ));
            } else {
                // Over the fill as it slides from one score to another.
                cell = cell.z_index(1).hover_fill(hover(t));
            }
            cell = cell.child(
                text(v.to_string())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .tabular_nums()
                    .color(if on { c.on_accent } else { c.text_strong }),
            );
            if let Some(f) = &self.on_change {
                let f = Rc::clone(f);
                cell = cell.on_press_with(move |s, a| f(s, a, v));
            }
            line = line.child(if v == at {
                pressable(t, cell, false)
            } else {
                cell.cursor(Cursor::Pointer)
            });
        }
        let mut out = col().w_full().gap(t.spacing.s2).child(line);
        if !self.low.is_empty() || !self.high.is_empty() {
            let end = |words: String| text(words).font_size(t.text.xs.size).color(c.text_muted);
            out = out.child(
                row()
                    .w_full()
                    .justify(Justify::SpaceBetween)
                    .gap(t.spacing.s4)
                    .child(end(self.low))
                    .child(end(self.high)),
            );
        }
        out
    }
}

/// The mouth of the face at `mood`, from 0 (sad) to 1 (glad), in a 100 by 100 space.
fn mouth(mood: f32) -> Path {
    let bend = (mood - 0.5) * 44.0;
    let ends = 66.0 - bend * 0.3;
    let mut p = Path::new();
    p.move_to(Point::new(31.0, ends))
        .quad_to(Point::new(50.0, ends + bend), Point::new(69.0, ends));
    p
}

/// The brows at `mood`: raised at the middle when sad, level when glad.
fn brows(mood: f32) -> Path {
    let tilt = (0.5 - mood).max(0.0) * 14.0;
    let lift = (mood - 0.5).max(0.0) * 6.0;
    let mut p = Path::new();
    p.move_to(Point::new(27.0, 31.0 - lift + tilt * 0.5))
        .line_to(Point::new(42.0, 31.0 - lift - tilt * 0.5))
        .move_to(Point::new(58.0, 31.0 - lift - tilt * 0.5))
        .line_to(Point::new(73.0, 31.0 - lift + tilt * 0.5));
    p
}

/// A mood on a slider, drawn as a face that goes from sad to glad with it, and named by the
/// word for where the slider is. The keys are a slider's.
pub struct MoodPicker<S> {
    key: Key,
    label: String,
    moods: Vec<String>,
    value: f64,
    dragging: bool,
    on_event: Option<Handler<S, SliderEvent>>,
}

impl<S: 'static> MoodPicker<S> {
    /// A mood named `label`, with `moods` its words from the saddest to the gladdest.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        moods: impl IntoIterator<Item = impl Into<String>>,
    ) -> MoodPicker<S> {
        MoodPicker {
            key: key.into(),
            label: label.into(),
            moods: moods.into_iter().map(Into::into).collect(),
            value: 0.5,
            dragging: false,
            on_event: None,
        }
    }

    /// The mood, from 0 to 1, in the model the app keeps.
    pub fn bind(mut self, model: &SliderModel, get: fn(&mut S) -> &mut SliderModel) -> Self {
        self.value = model.value();
        self.dragging = model.is_dragging();
        self.on_event = Some(Rc::new(move |s, _, ev| get(s).apply(ev)));
        self
    }

    /// Builds the face, its word and the slider.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let mood = if self.value.is_finite() {
            self.value.clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        let ink: Color = if mood < 0.5 {
            c.danger.mix(c.warning, mood * 2.0)
        } else {
            c.warning.mix(c.success, mood * 2.0 - 1.0)
        };
        let word = (!self.moods.is_empty()).then(|| {
            let i = (mood * self.moods.len() as f32) as usize;
            self.moods[i.min(self.moods.len() - 1)].clone()
        });
        let view = Rect::new(0.0, 0.0, 100.0, 100.0);
        let size = scaled(t, 112.0);
        let part = |p: Path, name: &str| {
            let mut e = path(p)
                .key(format!("{key}:{name}"))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(size, size)
                .view_box(view)
                .a11y_hidden(true);
            if !self.dragging {
                e = e.animate(slip_spring());
            }
            e
        };
        let mut eyes = Path::circle(Point::new(35.0, 43.0), 4.0);
        eyes.arc(Point::new(65.0, 43.0), 4.0, 4.0, 0.0, std::f32::consts::TAU);
        let face = el()
            .size(size, size)
            .shrink(0.0)
            .child(
                part(Path::circle(Point::new(50.0, 50.0), 46.0), "head")
                    .path_fill(ink.with_alpha(0.14))
                    .path_stroke(ink, 3.5),
            )
            .child(part(eyes, "eyes").path_fill(ink))
            .child(
                part(brows(mood), "brows")
                    .path_stroke(ink, 4.0)
                    .stroke_cap(weft::Cap::Round)
                    .path_morph(1),
            )
            .child(
                part(mouth(mood), "mouth")
                    .path_stroke(ink, 4.5)
                    .stroke_cap(weft::Cap::Round)
                    .path_morph(1),
            );
        let mut slider = Slider::new(format!("{key}:slider"), self.label)
            .range(0.0, 1.0)
            .step(0.05)
            .value(f64::from(mood))
            .dragging(self.dragging);
        if let Some(w) = &word {
            slider = slider.value_text(w.clone());
        }
        if let Some(f) = self.on_event {
            slider = slider.on_event(move |s, a, ev| f(s, a, ev));
        }
        let mut out = col()
            .key(key.clone())
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(face);
        if let Some(w) = word {
            // One slot, so a longer word does not move what is under it.
            out = out.child(
                row()
                    .w_full()
                    .h(t.text.md.line)
                    .justify(Justify::Center)
                    .child(switch_in(
                        format!("{key}:word:{w}"),
                        Travel::Swap,
                        t,
                        text(w)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )),
            );
        }
        out.child(slider.build(cx).w_full().max_w(scaled(t, 280.0)))
    }
}
