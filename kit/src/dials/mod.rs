//! Values set by hand: dials, pads, rulers, and colours.
//!
//! Every value can be set with the pointer and with the keys, is said to assistive tools, and
//! holds on to a drag that leaves its box. The words a part shows are the app's.

use std::rc::Rc;

use weft::{
    Act, Adjust, Color, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Role, Theme, el, row,
};

use crate::look::{Handler, snap};
use crate::range_slider::{RangeHandle, RangeSliderEvent};
use crate::slider::SliderEvent;

mod curve;
mod faders;
mod media;
mod meter;
mod pads;
mod palette;
mod ratio;
mod rounds;
mod ruler;
mod sliders;
mod swatches;
mod wave;
mod wheel;

pub use curve::{CubicBezier, CurveEditor, CurveEvent, CurveLabels, CurveModel};
pub use faders::{BandsEvent, BandsModel, Equalizer, VerticalFader, bend_bands};
pub use media::{Chapter, TimelineModel, TimelineScrubber, TrimSlider};
pub use meter::{MeterModel, PeakMeter};
pub use pads::{JoyPad, PadEvent, PadModel, XyPad};
pub use palette::{ImagePalette, MainColor, main_colors};
pub use ratio::{ContrastCheck, ContrastLabels};
pub use rounds::{AngleSlider, ArcSlider, Compass, Thermostat, unwrap_heading};
pub use ruler::{RulerEvent, RulerModel, RulerSlider};
pub use sliders::{BalanceSlider, HistogramSlider, ScrubSlider, StepSlider, StepStop};
pub use swatches::{ColorScale, NamedColor, NamedPalette, PalettePicker, SwatchGrid, color_scale};
pub use wave::{WaveSlider, wave_track_points};
pub use wheel::{ShadeModel, ShadeShape, ShadeWheel, shade_at, shade_point};

/// The words for a value, from the app.
pub(crate) type Words = Rc<dyn Fn(f64) -> String>;

/// The thumb of a track.
pub(crate) const THUMB: f32 = 20.0;

/// `px`, or what a narrow window has room for beside a page's margins: for a round dial or a
/// grid, which is drawn to the px and cannot give way to what holds it.
pub(crate) fn fit(cx: &Cx, px: f32) -> f32 {
    px.min((cx.size().0 - 80.0).max(120.0))
}

/// `e` at `width` px, or at the width of what holds it where that is narrower.
pub(crate) fn fluid<S>(e: El<S>, width: f32) -> El<S> {
    row().w_full().child(e.w(width).min_w(0.0).shrink(1.0))
}

/// The fades into `paper` at the two ends of a strip that slides in a box `tall` px high, so
/// that a number at an end is not cut through.
pub(crate) fn end_fades<S>(paper: Color, tall: f32) -> [El<S>; 2] {
    let fade = |angle: f32| {
        el().absolute()
            .top(1.0)
            .size(48.0, tall - 2.0)
            .linear_gradient(angle, [(0.0, paper.with_alpha(0.0)), (1.0, paper)])
    };
    [fade(270.0).left(0.0), fade(90.0).right(0.0)]
}

/// The range a value moves in and the step it moves by, made safe: finite, `min < max`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Scale {
    pub fn new(min: f64, max: f64, step: f64) -> Scale {
        let (mut min, mut max) = (
            if min.is_finite() { min } else { 0.0 },
            if max.is_finite() { max } else { 0.0 },
        );
        if max < min {
            (min, max) = (max, min);
        }
        if !(max - min).is_finite() {
            (min, max) = (-1e12, 1e12);
        }
        if max <= min {
            max = min + 1.0;
        }
        let step = if step.is_finite() && step > 0.0 {
            step.min(max - min)
        } else {
            0.0
        };
        Scale { min, max, step }
    }

    pub fn span(&self) -> f64 {
        self.max - self.min
    }

    /// `v` on the step grid and in the range; not a number is the low end.
    pub fn snap(&self, v: f64) -> f64 {
        if v.is_nan() {
            self.min
        } else {
            snap(v, self.min, self.max, self.step)
        }
    }

    /// Where `v` lies, 0 to 1.
    pub fn frac(&self, v: f64) -> f32 {
        ((self.snap(v) - self.min) / self.span()).clamp(0.0, 1.0) as f32
    }

    /// The value at a share of the range.
    pub fn at(&self, frac: f32) -> f64 {
        self.snap(self.min + f64::from(frac.clamp(0.0, 1.0)) * self.span())
    }

    /// What one arrow key moves.
    pub fn nudge(&self) -> f64 {
        if self.step > 0.0 {
            self.step
        } else {
            self.span() / 100.0
        }
    }

    /// `v` moved `by`, on the step grid. From between two steps it goes to the nearer of them on
    /// that side first, so one key never moves more than it says.
    fn moved(&self, v: f64, by: f64) -> f64 {
        let to = v + by;
        if self.step <= 0.0 {
            return self.snap(to);
        }
        let steps = (to - self.min) / self.step;
        let steps = if by > 0.0 {
            (steps + 1e-4).floor()
        } else {
            (steps - 1e-4).ceil()
        };
        self.snap(self.min + steps * self.step)
    }

    /// The value the key `name` asks for, from `v`. Left and Right follow the reading direction.
    pub fn key(&self, name: &str, rtl: bool, v: f64) -> Option<f64> {
        let n = self.nudge();
        let by = match name {
            "ArrowRight" if rtl => -n,
            "ArrowLeft" if rtl => n,
            "ArrowRight" | "ArrowUp" => n,
            "ArrowLeft" | "ArrowDown" => -n,
            "PageUp" => 10.0 * n,
            "PageDown" => -10.0 * n,
            "Home" => return Some(self.snap(self.min)),
            "End" => return Some(self.snap(self.max)),
            _ => return None,
        };
        Some(self.moved(v, by))
    }

    /// `v` with as many decimals as the step has.
    pub fn words(&self, v: f64) -> String {
        let step = self.nudge();
        let decimals = (0..4)
            .find(|&d| {
                let scaled = step * 10f64.powi(d);
                (scaled - scaled.round()).abs() < 1e-6
            })
            .unwrap_or(2) as usize;
        let text = format!("{v:.decimals$}");
        if text.starts_with('-') && text.bytes().all(|b| matches!(b, b'-' | b'0' | b'.')) {
            text[1..].to_owned()
        } else {
            text
        }
    }

    /// [`Scale::words`] unless the app has its own.
    pub fn say(&self, format: &Option<Words>, v: f64) -> String {
        match format {
            Some(f) => f(v),
            None => self.words(v),
        }
    }
}

/// One focusable value for keys and assistive tools.
pub(crate) struct Node<S> {
    pub scale: Scale,
    pub value: f64,
    pub words: String,
    pub disabled: bool,
    pub dragging: bool,
    pub emit: Option<Handler<S, SliderEvent>>,
}

/// Makes `el` a slider named `label`: its role, value, focus ring, keys and tool actions.
pub(crate) fn slider_node<S: 'static>(
    t: &Theme,
    el: El<S>,
    label: impl Into<String>,
    node: Node<S>,
) -> El<S> {
    let Node {
        scale,
        value,
        words,
        disabled,
        dragging,
        emit,
    } = node;
    let mut out = el
        .role(Role::Slider)
        .label(label)
        .range(value, scale.min, scale.max, scale.nudge())
        .value_text(words);
    if disabled {
        return out.disabled(true);
    }
    out = out.focusable().focus_ring(t.colors.focus_ring);
    if let Some(h) = emit {
        let adjust = Rc::clone(&h);
        out = out
            .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let m = ev.mods;
                if m.cmd || m.ctrl || m.alt {
                    return false;
                }
                if ev.key.as_str() == "Escape" && dragging {
                    h(s, a, SliderEvent::Cancel);
                    return true;
                }
                match scale.key(ev.key.as_str(), a.rtl(), value) {
                    Some(to) => {
                        h(s, a, SliderEvent::Step(to));
                        true
                    }
                    None => false,
                }
            })
            .on_adjust_with(move |s, a, adj| {
                let to = match adj {
                    Adjust::Increment => scale.moved(value, scale.nudge()),
                    Adjust::Decrement => scale.moved(value, -scale.nudge()),
                    Adjust::Set(v) if v.is_finite() => scale.snap(v),
                    Adjust::Set(_) => return,
                };
                adjust(s, a, SliderEvent::Step(to));
            });
    }
    out
}

/// Sets a value from where a drag is, and gives the focus to `focus`.
pub(crate) fn drag_value<S: 'static>(
    root: El<S>,
    focus: Key,
    emit: Option<Handler<S, SliderEvent>>,
    value_of: impl Fn(&DragEvent) -> f64 + 'static,
) -> El<S> {
    let Some(h) = emit else {
        return root;
    };
    root.cursor(Cursor::Pointer)
        .on_drag_with(move |s, a, ev: DragEvent| match ev.phase {
            DragPhase::Start => {
                a.focus(focus.clone());
                h(s, a, SliderEvent::Begin);
                h(s, a, SliderEvent::Drag(value_of(&ev)));
            }
            DragPhase::Move => h(s, a, SliderEvent::Drag(value_of(&ev))),
            DragPhase::End => h(s, a, SliderEvent::End),
        })
}

/// The share along the line the pointer is at, in a track `inset` in from the box's ends.
pub(crate) fn along(ev: &DragEvent, inset: f32) -> f32 {
    let x = if ev.rtl { ev.size.w - ev.at.x } else { ev.at.x };
    ((x - inset) / (ev.size.w - 2.0 * inset).max(1.0)).clamp(0.0, 1.0)
}

/// What one handle of a pair says, as the pair's events.
pub(crate) fn handle_of<S: 'static>(
    emit: &Option<Handler<S, RangeSliderEvent>>,
    handle: RangeHandle,
) -> Option<Handler<S, SliderEvent>> {
    let h = Rc::clone(emit.as_ref()?);
    Some(Rc::new(move |s, a, ev| {
        let ev = match ev {
            SliderEvent::Begin => RangeSliderEvent::Begin(handle),
            SliderEvent::Drag(v) => RangeSliderEvent::Drag(v),
            SliderEvent::End => RangeSliderEvent::End,
            SliderEvent::Step(v) => RangeSliderEvent::Step(handle, v),
            SliderEvent::Cancel => RangeSliderEvent::Cancel,
        };
        h(s, a, ev);
    }))
}

/// A drag over a pair of handles: the press takes the nearer one.
pub(crate) fn drag_pair<S: 'static>(
    root: El<S>,
    keys: [Key; 2],
    values: (f64, f64),
    emit: Option<Handler<S, RangeSliderEvent>>,
    value_of: impl Fn(&DragEvent) -> f64 + 'static,
) -> El<S> {
    let Some(h) = emit else {
        return root;
    };
    root.cursor(Cursor::Pointer)
        .on_drag_with(move |s, a, ev: DragEvent| {
            let to = value_of(&ev);
            match ev.phase {
                DragPhase::Start => {
                    let (lo, hi) = values;
                    // Where both sit on one spot, the side of the press says which.
                    let low = (to - lo).abs() < (to - hi).abs() || (lo == hi && to < lo);
                    let handle = if low {
                        RangeHandle::Start
                    } else {
                        RangeHandle::End
                    };
                    a.focus(keys[usize::from(!low)].clone());
                    h(s, a, RangeSliderEvent::Begin(handle));
                    h(s, a, RangeSliderEvent::Drag(to));
                }
                DragPhase::Move => h(s, a, RangeSliderEvent::Drag(to)),
                DragPhase::End => h(s, a, RangeSliderEvent::End),
            }
        })
}

/// The round thumb of a track.
pub(crate) fn thumb<S>(t: &Theme) -> El<S> {
    el().size(THUMB, THUMB)
        .shrink(0.0)
        .radius(THUMB / 2.0)
        .fill(t.colors.raised)
        .border(1.5, t.colors.accent)
        .cursor(Cursor::Grab)
}

/// The fill of a track that nothing has filled, a [`Slider`](crate::Slider)'s.
pub(crate) fn groove(t: &Theme) -> Color {
    t.colors.line_strong
}

#[cfg(test)]
mod tests {
    use super::Scale;

    #[test]
    fn a_broken_range_is_made_usable() {
        let s = Scale::new(f64::NAN, f64::INFINITY, -1.0);
        assert!(s.min < s.max);
        assert_eq!(s.snap(f64::NAN), s.min);
        assert_eq!(Scale::new(5.0, 5.0, 1.0).frac(f64::MAX), 1.0);
        assert!(Scale::new(-f64::MAX, f64::MAX, 1.0).frac(0.0).is_finite());
    }

    #[test]
    fn a_key_never_moves_a_value_more_than_a_step() {
        let s = Scale::new(0.0, 100.0, 10.0);
        let key = |name, v| s.key(name, false, v);
        assert_eq!(key("ArrowRight", 35.0), Some(40.0));
        assert_eq!(key("ArrowLeft", 35.0), Some(30.0));
        assert_eq!(key("ArrowRight", 40.0), Some(50.0));
        // Seven tenths as an `f32` holds it, times a hundred.
        assert_eq!(key("ArrowRight", 69.999_998), Some(80.0));
        assert_eq!(key("ArrowLeft", 70.000_002), Some(60.0));
        assert_eq!(key("ArrowRight", 100.0), Some(100.0));
    }

    #[test]
    fn words_have_the_decimals_of_the_step() {
        assert_eq!(Scale::new(0.0, 1.0, 0.25).words(0.5), "0.50");
        assert_eq!(Scale::new(-10.0, 10.0, 1.0).words(-0.0), "0");
    }
}
