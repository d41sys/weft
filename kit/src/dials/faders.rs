//! Upright faders: one, and several in a row with the curve through them.

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Cursor, Cx, DragEvent, DragPhase, El, Join, Key, Path, Point, Rect, Theme,
    col, el, path, row, text,
};

use super::{Node, Scale, Words, drag_value, fit, groove, slider_node};
use crate::look::{Handler, quick, scaled, slip_spring};
use crate::slider::{SliderEvent, SliderModel};

const CAP_W: f32 = 26.0;
const CAP_H: f32 = 16.0;
const COLUMN: f32 = 44.0;

/// The groove, the fill from `from` to `at` (shares from the bottom) and the cap of one fader,
/// `tall` px high and `column` wide. `moves` is off while the finger holds it.
fn channel<S>(
    t: &Theme,
    key: &str,
    (column, tall): (f32, f32),
    at: f32,
    from: f32,
    moves: bool,
    cap: El<S>,
) -> El<S> {
    let c = &t.colors;
    let run = tall - CAP_H;
    let y = |share: f32| CAP_H / 2.0 + (1.0 - share) * run;
    let mut fill = el()
        .key(format!("{key}:fill"))
        .absolute()
        .left((column - 4.0) / 2.0)
        .top(y(at.max(from)))
        .size(4.0, (at - from).abs() * run)
        .fill(c.accent);
    let mut cap = cap
        .absolute()
        .left((column - CAP_W) / 2.0)
        .top((1.0 - at) * run)
        .size(CAP_W, CAP_H)
        .radius(t.radii.small)
        .fill(c.raised)
        .border(1.5, c.accent)
        .cursor(Cursor::Grab);
    if moves {
        fill = fill.animate(slip_spring());
        cap = cap.animate(slip_spring());
    }
    el().size(column, tall)
        .shrink(0.0)
        .child(
            el().absolute()
                .left((column - 4.0) / 2.0)
                .top(CAP_H / 2.0)
                .size(4.0, run)
                .radius(2.0)
                .fill(groove(t)),
        )
        .child(fill)
        .child(cap)
}

fn share_up(y: f32, tall: f32) -> f32 {
    (1.0 - (y - CAP_H / 2.0) / (tall - CAP_H).max(1.0)).clamp(0.0, 1.0)
}

/// An upright fader with its value over it and its name under it.
pub struct VerticalFader<S> {
    key: Key,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    origin: Option<f64>,
    height: f32,
    dragging: bool,
    disabled: bool,
    format: Option<Words>,
    on_event: Option<Handler<S, SliderEvent>>,
}

impl<S: 'static> VerticalFader<S> {
    /// A fader named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> VerticalFader<S> {
        VerticalFader {
            key: key.into(),
            label: label.into(),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            value: 0.0,
            origin: None,
            height: 160.0,
            dragging: false,
            disabled: false,
            format: None,
            on_event: None,
        }
    }

    /// The range.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// The step.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// The value.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// Where the fill starts: the bottom unless said (0 for a fader of gain).
    pub fn origin(mut self, at: f64) -> Self {
        self.origin = Some(at);
        self
    }

    /// The length of the track in px (160).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px;
        self
    }

    /// The words for a value.
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, SliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &SliderModel, get: fn(&mut S) -> &mut SliderModel) -> Self {
        self.value = model.value();
        self.dragging = model.is_dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let scale = Scale::new(self.min, self.max, self.step);
        let value = scale.snap(self.value);
        let words = scale.say(&self.format, value);
        let tall = self.height.clamp(64.0, 800.0);
        let cap_key = Key::from(format!("{}:cap", self.key));
        let cap = slider_node(
            t,
            el().key(cap_key.clone()),
            self.label.clone(),
            Node {
                scale,
                value,
                words: words.clone(),
                disabled: self.disabled,
                dragging: self.dragging,
                emit: self.on_event.clone(),
            },
        );
        let track = channel(
            t,
            self.key.as_str(),
            (COLUMN, tall),
            scale.frac(value),
            scale.frac(self.origin.unwrap_or(scale.min)),
            !self.dragging,
            cap,
        );
        let track = if self.disabled {
            track.cursor(Cursor::NotAllowed)
        } else {
            drag_value(track, cap_key, self.on_event, move |ev| {
                scale.at(share_up(ev.at.y, ev.size.h))
            })
        };
        col()
            .key(self.key)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .min_w(scaled(t, 56.0))
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(
                text(words)
                    .tabular_nums()
                    .a11y_hidden(true)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(track)
            .child(
                text(self.label)
                    .a11y_hidden(true)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            )
    }
}

/// `values` with band `i` moved to `to`, and its neighbours pulled after it: each step away
/// takes `spread` (0 to 1) of what the one before took. All stay in `[min, max]`.
pub fn bend_bands(values: &[f64], i: usize, to: f64, spread: f32, min: f64, max: f64) -> Vec<f64> {
    let scale = Scale::new(min, max, 0.0);
    let Some(&was) = values.get(i) else {
        return values.to_vec();
    };
    let spread = if spread.is_finite() {
        f64::from(spread.clamp(0.0, 1.0))
    } else {
        0.0
    };
    let delta = scale.snap(to) - scale.snap(was);
    values
        .iter()
        .enumerate()
        .map(|(j, &v)| {
            let apart = i32::try_from(i.abs_diff(j)).unwrap_or(i32::MAX);
            let share = if apart == 0 { 1.0 } else { spread.powi(apart) };
            scale.snap(scale.snap(v) + delta * share)
        })
        .collect()
}

/// What happens to a [`BandsModel`].
#[derive(Clone, Debug, PartialEq)]
pub enum BandsEvent {
    /// The pointer took hold of the band of this number.
    Begin(usize),
    /// The bands are now these.
    Change(Vec<f64>),
    /// The button went up.
    End,
    /// Escape while held: back to what they were.
    Cancel,
}

/// What [`Equalizer`] needs the app to keep.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BandsModel {
    values: Vec<f64>,
    origin: Option<(usize, Vec<f64>)>,
}

impl BandsModel {
    /// Bands at `values`.
    pub fn new(values: impl IntoIterator<Item = f64>) -> BandsModel {
        BandsModel {
            values: values.into_iter().collect(),
            origin: None,
        }
    }

    /// The values, one a band.
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// Sets the values, as a preset does.
    pub fn set(&mut self, values: impl IntoIterator<Item = f64>) {
        self.values = values.into_iter().collect();
        self.origin = None;
    }

    /// Whether the pointer holds a band.
    pub fn is_dragging(&self) -> bool {
        self.origin.is_some()
    }

    /// Does what the bands say.
    pub fn apply(&mut self, ev: BandsEvent) {
        match ev {
            BandsEvent::Begin(i) => self.origin = Some((i, self.values.clone())),
            BandsEvent::Change(v) => self.values = v,
            BandsEvent::End => self.origin = None,
            BandsEvent::Cancel => {
                if let Some((_, was)) = self.origin.take() {
                    self.values = was;
                }
            }
        }
    }
}

/// The smooth line through the caps: a spline that passes through every point.
fn spline(points: &[Point]) -> Path {
    let mut p = Path::new();
    let Some(&first) = points.first() else {
        return p;
    };
    p.move_to(first);
    let at = |i: usize| points[i.min(points.len() - 1)];
    for i in 0..points.len().saturating_sub(1) {
        let (a, b, c, d) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
        p.cubic_to(
            Point::new(b.x + (c.x - a.x) / 6.0, b.y + (c.y - a.y) / 6.0),
            Point::new(c.x - (d.x - b.x) / 6.0, c.y - (d.y - b.y) / 6.0),
            c,
        );
    }
    p
}

/// Faders side by side with the curve through them; pulling one can pull its neighbours.
pub struct Equalizer<S> {
    key: Key,
    label: String,
    bands: Vec<String>,
    values: Vec<f64>,
    min: f64,
    max: f64,
    step: f64,
    spread: f32,
    height: f32,
    held: Option<(usize, Vec<f64>)>,
    disabled: bool,
    format: Option<Words>,
    on_event: Option<Handler<S, BandsEvent>>,
}

impl<S: 'static> Equalizer<S> {
    /// Bands named `bands` (the first 32), the group named `label`, from -12 to 12.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        bands: impl IntoIterator<Item = impl Into<String>>,
    ) -> Equalizer<S> {
        Equalizer {
            key: key.into(),
            label: label.into(),
            bands: bands.into_iter().take(32).map(Into::into).collect(),
            values: Vec::new(),
            min: -12.0,
            max: 12.0,
            step: 0.5,
            spread: 0.0,
            height: 150.0,
            held: None,
            disabled: false,
            format: None,
            on_event: None,
        }
    }

    /// The range.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// The step.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// How much of a drag the next band takes, 0 (only the held one) to 1.
    pub fn spread(mut self, spread: f32) -> Self {
        self.spread = spread;
        self
    }

    /// The length of the tracks in px (150).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px;
        self
    }

    /// The values, one a band.
    pub fn values(mut self, values: impl IntoIterator<Item = f64>) -> Self {
        self.values = values.into_iter().collect();
        self
    }

    /// The words for a value.
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, BandsEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &BandsModel, get: fn(&mut S) -> &mut BandsModel) -> Self {
        self.values = model.values.clone();
        self.held = model.origin.clone();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let scale = Scale::new(self.min, self.max, self.step);
        let n = self.bands.len();
        let values: Vec<f64> = (0..n)
            .map(|i| scale.snap(self.values.get(i).copied().unwrap_or(0.0)))
            .collect();
        let tall = self.height.clamp(64.0, 600.0);
        // Wider with larger text, so that a band's value stays on one line, while there is room.
        let bands = n.max(1) as f32;
        let column = (fit(cx, scaled(t, COLUMN) * bands) / bands).max(COLUMN);
        let zero = scale.frac(0.0);
        let held = self.held.as_ref().map(|h| h.0);
        let (spread, dragging) = (self.spread, self.held.is_some());

        let caps: Vec<Point> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                Point::new(
                    (i as f32 + 0.5) * column,
                    CAP_H / 2.0 + (1.0 - scale.frac(v)) * (tall - CAP_H),
                )
            })
            .collect();
        let width = bands * column;
        let mut curve = path(spline(&caps))
            .key(format!("{}:curve", self.key))
            .view_box(Rect::new(0.0, 0.0, width, tall))
            .size(width, tall)
            .absolute()
            .left(0.0)
            .top(0.0)
            .ignore_pointer()
            .a11y_hidden(true)
            .path_stroke(c.accent.with_alpha(0.7), 2.0)
            .stroke_cap(Cap::Round)
            .stroke_join(Join::Round)
            .path_morph(n as u64);
        if !dragging {
            curve = curve.animate(slip_spring());
        }

        let mut bank = row();
        for (i, name) in self.bands.iter().enumerate() {
            let key = format!("{}:band{i}", self.key);
            let step_to = self.on_event.clone().map(|h| {
                let values = values.clone();
                let one: Handler<S, SliderEvent> = Rc::new(move |s, a, ev| match ev {
                    SliderEvent::Step(v) => {
                        let mut next = values.clone();
                        next[i] = v;
                        h(s, a, BandsEvent::Change(next));
                    }
                    SliderEvent::Cancel => h(s, a, BandsEvent::Cancel),
                    _ => {}
                });
                one
            });
            let cap = slider_node(
                t,
                el().key(format!("{key}:cap")),
                name.clone(),
                Node {
                    scale,
                    value: values[i],
                    words: scale.say(&self.format, values[i]),
                    disabled: self.disabled,
                    dragging,
                    emit: step_to,
                },
            );
            bank = bank.child(channel(
                t,
                &key,
                (column, tall),
                scale.frac(values[i]),
                zero,
                !dragging,
                cap,
            ));
        }
        let mut bank = el()
            .size(width, tall)
            .child(
                el().absolute()
                    .left(0.0)
                    .top(CAP_H / 2.0 + (1.0 - zero) * (tall - CAP_H))
                    .size(width, 1.0)
                    .fill(c.line),
            )
            // Behind the caps, which it would cut through.
            .child(curve)
            .child(bank)
            // The values grow from the low band to the high one in every language.
            .dir(weft::Direction::Ltr);
        if self.disabled {
            bank = bank.cursor(Cursor::NotAllowed);
        } else if let Some(h) = self.on_event.clone() {
            // What the bands were when the press took hold: the bend is measured from there.
            let base = self.held.map(|h| h.1).unwrap_or_else(|| values.clone());
            let key = self.key.clone();
            bank = bank.on_drag_with(move |s, a, ev: DragEvent| {
                if n == 0 {
                    return;
                }
                let under = ((ev.at.x / column).floor().max(0.0) as usize).min(n - 1);
                let i = held.unwrap_or(under);
                let to = scale.at(share_up(ev.at.y, tall));
                let bent = |from: &[f64]| {
                    bend_bands(from, i, to, spread, scale.min, scale.max)
                        .into_iter()
                        .map(|v| scale.snap(v))
                        .collect()
                };
                match ev.phase {
                    DragPhase::Start => {
                        a.focus(format!("{key}:band{i}:cap"));
                        h(s, a, BandsEvent::Begin(i));
                        h(s, a, BandsEvent::Change(bent(&base)));
                    }
                    DragPhase::Move => h(s, a, BandsEvent::Change(bent(&base))),
                    DragPhase::End => h(s, a, BandsEvent::End),
                }
            });
        }

        let names = row()
            .dir(weft::Direction::Ltr)
            .children(self.bands.iter().enumerate().map(|(i, name)| {
                let strong = held == Some(i);
                col()
                    .w(column)
                    .align(Align::Center)
                    .a11y_hidden(true)
                    .child(
                        text(scale.say(&self.format, values[i]))
                            .tabular_nums()
                            .font_size(t.text.xs.size)
                            .color(if strong { c.accent } else { c.text_strong })
                            .animate(quick(t)),
                    )
                    .child(
                        text(name.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
            }));
        col()
            .key(self.key)
            .role(weft::Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(bank)
            .child(names)
    }
}

#[cfg(test)]
mod tests {
    use super::bend_bands;

    #[test]
    fn neighbours_take_less_the_further_they_are() {
        let v = bend_bands(&[0.0; 4], 0, 8.0, 0.5, -12.0, 12.0);
        assert_eq!(v, [8.0, 4.0, 2.0, 1.0]);
        assert_eq!(bend_bands(&[1.0], 5, 8.0, 0.5, -12.0, 12.0), [1.0]);
        assert!(bend_bands(&[], 0, f64::NAN, f32::NAN, 0.0, 1.0).is_empty());
    }
}
