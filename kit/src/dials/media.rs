//! Time: a scrubber for what plays, and a trimmer with two ends.

use std::rc::Rc;

use weft::{
    Act, Align, ColorExt, Cursor, Cx, DragEvent, El, ImageFit, Justify, Key, Picture, Point, col,
    el, image, row, text,
};

use super::{
    Node, Scale, Words, along, drag_pair, drag_value, groove, handle_of, slider_node, thumb,
};
use crate::card::{CardStyle, card_frame};
use crate::look::{Handler, quick, scaled, slip_spring};
use crate::range_slider::{RangeHandle, RangeSliderEvent, RangeSliderModel};
use crate::slider::SliderEvent;

/// What a [`TimelineScrubber`] needs the app to keep: where it is and where the pointer is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimelineModel {
    position: f64,
    origin: Option<f64>,
    hover: Option<f32>,
}

impl TimelineModel {
    /// A timeline at `position` seconds.
    pub fn new(position: f64) -> TimelineModel {
        TimelineModel {
            position,
            ..TimelineModel::default()
        }
    }

    /// Where it is, in seconds.
    pub fn position(&self) -> f64 {
        self.position
    }

    /// Moves it as playback goes on; nothing while the pointer holds it.
    pub fn set_position(&mut self, secs: f64) {
        if self.origin.is_none() {
            self.position = secs;
        }
    }

    /// Whether the pointer holds it.
    pub fn is_dragging(&self) -> bool {
        self.origin.is_some()
    }

    /// Where the pointer is over the track, 0 to 1.
    pub fn hover(&self) -> Option<f32> {
        self.hover
    }

    /// Does what the slider says.
    pub fn apply(&mut self, ev: SliderEvent) {
        match ev {
            SliderEvent::Begin => self.origin = Some(self.position),
            SliderEvent::Drag(v) => {
                if self.origin.is_some() {
                    self.position = v;
                }
            }
            SliderEvent::End => self.origin = None,
            SliderEvent::Step(v) => self.position = v,
            SliderEvent::Cancel => {
                if let Some(was) = self.origin.take() {
                    self.position = was;
                }
            }
        }
    }
}

/// A named part of what plays, from `at` seconds to the next one.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    at: f64,
    title: String,
}

impl Chapter {
    /// The chapter `title`, starting `at` seconds in.
    pub fn new(at: f64, title: impl Into<String>) -> Chapter {
        Chapter {
            at,
            title: title.into(),
        }
    }
}

/// `m:ss`, or `h:mm:ss` from an hour on.
fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The stretches the chapters cut `0..=dur` into: start, end and title.
fn stretches(chapters: &[Chapter], dur: f64) -> Vec<(f64, f64, &str)> {
    let mut cuts: Vec<(f64, &str)> = chapters
        .iter()
        .filter(|c| c.at >= 0.0 && c.at < dur)
        .map(|c| (c.at, c.title.as_str()))
        .collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    cuts.dedup_by(|a, b| a.0 == b.0);
    cuts.truncate(64);
    if cuts.first().is_none_or(|c| c.0 > 0.0) {
        cuts.insert(0, (0.0, ""));
    }
    let ends = cuts.iter().skip(1).map(|c| c.0).chain([dur]);
    cuts.iter()
        .zip(ends)
        .map(|(&(from, title), to)| (from, to, title))
        .collect()
}

type Preview<S> = Rc<dyn Fn(&Cx, f64) -> El<S>>;
type Bind<S> = (TimelineModel, fn(&mut S) -> &mut TimelineModel);

/// The bar under a film or a recording: what is loaded, its chapters, and a card at the
/// pointer that shows what is there. Arrows move 5 s (30 s with Page keys, or to the next
/// chapter with Alt).
pub struct TimelineScrubber<S> {
    key: Key,
    label: String,
    duration: f64,
    position: f64,
    buffered: f64,
    chapters: Vec<Chapter>,
    preview: Option<Preview<S>>,
    format: Option<Words>,
    disabled: bool,
    bind: Option<Bind<S>>,
}

/// The width of the card at the pointer, px.
const CARD: f32 = 160.0;
/// The height of the pointer's band over the track.
const BAND: f32 = 28.0;

impl<S: 'static> TimelineScrubber<S> {
    /// A scrubber named `label` over `duration` seconds.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        duration: f64,
    ) -> TimelineScrubber<S> {
        TimelineScrubber {
            key: key.into(),
            label: label.into(),
            duration,
            position: 0.0,
            buffered: 0.0,
            chapters: Vec::new(),
            preview: None,
            format: None,
            disabled: false,
            bind: None,
        }
    }

    /// How far it has loaded, in seconds.
    pub fn buffered(mut self, secs: f64) -> Self {
        self.buffered = secs;
        self
    }

    /// The chapters (the first 64).
    pub fn chapters(mut self, chapters: impl IntoIterator<Item = Chapter>) -> Self {
        self.chapters = chapters.into_iter().collect();
        self
    }

    /// What the card at the pointer shows above the time, as a frame of the film at it.
    pub fn preview(mut self, f: impl Fn(&Cx, f64) -> El<S> + 'static) -> Self {
        self.preview = Some(Rc::new(f));
        self
    }

    /// The words for a time in seconds (`m:ss` unless said).
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Shows and moves the model `get` finds in the state.
    pub fn bind(mut self, model: &TimelineModel, get: fn(&mut S) -> &mut TimelineModel) -> Self {
        self.position = model.position;
        self.bind = Some((*model, get));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dur = if self.duration.is_finite() {
            self.duration.clamp(1.0, 1e9)
        } else {
            1.0
        };
        let scale = Scale::new(0.0, dur, 0.0);
        let value = scale.snap(self.position);
        let at = scale.frac(value);
        let loaded = scale.frac(self.buffered);
        let say = |v: f64| match &self.format {
            Some(f) => f(v),
            None => clock(v),
        };
        let parts = stretches(&self.chapters, dur);
        let chapter_at = |v: f64| parts.iter().rev().find(|p| p.0 <= v).map_or("", |p| p.2);
        let model = self.bind.map(|b| b.0).unwrap_or_default();
        let dragging = model.is_dragging();
        // The card follows the pointer, and the finger while it drags.
        let shown = if self.disabled {
            None
        } else if dragging {
            Some(at)
        } else {
            model.hover.filter(|h| h.is_finite())
        };

        let mut segments = row()
            .absolute()
            .start(0.0)
            .w_full()
            .top(0.0)
            .h(BAND)
            .gap(2.0)
            .align(Align::Center)
            .a11y_hidden(true);
        for (i, &(from, to, _)) in parts.iter().enumerate() {
            let share = |v: f32| {
                let (a, b) = (scale.frac(from), scale.frac(to));
                ((v - a) / (b - a).max(f32::EPSILON)).clamp(0.0, 1.0)
            };
            let under = shown.is_some_and(|h| {
                let v = f64::from(h) * dur;
                v >= from && v < to
            });
            let layer = |w: f32, ink| {
                el().absolute()
                    .start(0.0)
                    .top(0.0)
                    .w_frac(w)
                    .h_full()
                    .fill(ink)
            };
            segments = segments.child(
                el().key(format!("{}:part{i}", self.key))
                    .grow((to - from) as f32 / dur as f32)
                    .w(0.0)
                    .h(if under { 8.0 } else { 4.0 })
                    .radius(2.0)
                    .clip()
                    .fill(groove(t))
                    .animate(quick(t))
                    .child(layer(share(loaded), c.text_muted.mix(c.page, 0.4)))
                    .child(layer(share(at), c.accent)),
            );
        }
        let mut knob = thumb(t)
            .size(14.0, 14.0)
            .absolute()
            .top((BAND - 14.0) / 2.0)
            .start_frac(at)
            .margin_start(-7.0)
            .fill(c.accent)
            .border(2.0, c.raised);
        if !dragging {
            knob = knob.animate(slip_spring());
        }
        let knob_key = Key::from(format!("{}:thumb", self.key));
        let emit: Option<Handler<S, SliderEvent>> = self.bind.map(|(_, get)| {
            let h: Handler<S, SliderEvent> =
                Rc::new(move |s: &mut S, _: &mut Act, ev| get(s).apply(ev));
            h
        });
        let mut words = say(value);
        if !chapter_at(value).is_empty() {
            words = format!("{words}, {}", chapter_at(value));
        }
        // Keys move in steps of five seconds.
        let keys = Scale::new(0.0, dur, 5.0);
        let mut knob = slider_node(
            t,
            knob.key(knob_key.clone()),
            self.label.clone(),
            Node {
                scale: Scale {
                    step: 5.0_f64.min(dur),
                    ..scale
                },
                value,
                words,
                disabled: self.disabled,
                dragging,
                emit: None,
            },
        );
        if let (Some(h), false) = (emit.clone(), self.disabled) {
            let starts: Vec<f64> = parts.iter().map(|p| p.0).collect();
            knob = knob.on_key_with(move |s, a, ev| {
                if ev.mods.cmd || ev.mods.ctrl {
                    return false;
                }
                let name = ev.key.as_str();
                if name == "Escape" && dragging {
                    h(s, a, SliderEvent::Cancel);
                    return true;
                }
                let later = match name {
                    "ArrowRight" => !a.rtl(),
                    "ArrowLeft" => a.rtl(),
                    _ => true,
                };
                let to = match name {
                    "ArrowLeft" | "ArrowRight" if ev.mods.alt => {
                        if later {
                            starts.iter().copied().find(|&m| m > value + 0.5)
                        } else {
                            starts.iter().rev().copied().find(|&m| m < value - 1.0)
                        }
                    }
                    _ if ev.mods.alt => None,
                    "ArrowRight" | "ArrowLeft" => Some(value + if later { 5.0 } else { -5.0 }),
                    "ArrowUp" => Some(value + 5.0),
                    "ArrowDown" => Some(value - 5.0),
                    "PageUp" => Some(value + 30.0),
                    "PageDown" => Some(value - 30.0),
                    "Home" => Some(0.0),
                    "End" => Some(dur),
                    _ => None,
                };
                let Some(to) = to else {
                    return false;
                };
                h(s, a, SliderEvent::Step(to.clamp(0.0, dur)));
                true
            });
            let h = emit.clone();
            knob = knob.on_adjust_with(move |s, a, adj| {
                let to = match adj {
                    weft::Adjust::Increment => value + keys.step,
                    weft::Adjust::Decrement => value - keys.step,
                    weft::Adjust::Set(v) if v.is_finite() => v,
                    weft::Adjust::Set(_) => return,
                };
                if let Some(h) = &h {
                    h(s, a, SliderEvent::Step(to.clamp(0.0, dur)));
                }
            });
        }
        let mut band = el()
            .key(format!("{}:track", self.key))
            .h(BAND)
            .child(segments)
            .child(knob);
        if let Some(part) = shown {
            let v = f64::from(part.clamp(0.0, 1.0)) * dur;
            let mut card = card_frame(t, CardStyle::Raised, col())
                .key(format!("{}:card", self.key))
                .absolute()
                .bottom(BAND + 4.0)
                // At the start it hangs from its start, at the end from its end, so it never
                // leaves the track.
                .start_frac(part)
                .margin_start(-CARD * part)
                .w(CARD)
                .pad(t.spacing.s2)
                .gap(2.0)
                .align(Align::Center)
                .z_index(10)
                .ignore_pointer();
            if let Some(preview) = &self.preview {
                card = card.child(preview(cx, v));
            }
            card = card.child(
                text(say(v))
                    .tabular_nums()
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
            if !chapter_at(v).is_empty() {
                card = card.child(
                    text(chapter_at(v))
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }
            band = band.child(card);
        }
        if self.disabled {
            band = band.cursor(Cursor::NotAllowed);
        } else if let Some((_, get)) = self.bind {
            band = drag_value(band, knob_key, emit, move |ev: &DragEvent| {
                scale.at(along(ev, 0.0))
            })
            .on_pointer_move_with(move |s, a, p: Point| {
                let Some(size) = a.box_size() else { return };
                let x = if a.rtl() { size.w - p.x } else { p.x };
                // A px is as fine as the card moves.
                let x = (x.round() / size.w.max(1.0)).clamp(0.0, 1.0);
                if get(s).hover == Some(x) {
                    a.view_unchanged();
                } else {
                    get(s).hover = Some(x);
                }
            })
            .on_hover_with(move |s, _, over| {
                if !over {
                    get(s).hover = None;
                }
            });
        }
        let small = |words: String| {
            text(words)
                .tabular_nums()
                .font_size(t.text.xs.size)
                .color(c.text_muted)
        };
        col()
            .key(self.key.clone())
            .min_w(200.0)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(band)
            .child(
                row()
                    .justify(Justify::SpaceBetween)
                    .gap(t.spacing.s3)
                    .a11y_hidden(true)
                    .child(small(say(value)).color(c.text_strong))
                    .child(small(chapter_at(value).to_owned()))
                    .child(small(say(dur))),
            )
    }
}

/// The most bars or frames a [`TrimSlider`] draws.
const MAX_PEAKS: usize = 120;
const MAX_FRAMES: usize = 24;
/// The width of a trimmer's handle.
const GRIP: f32 = 14.0;

/// Two ends over a sound's waveform or a film's frames: what is between them is kept.
pub struct TrimSlider<S> {
    key: Key,
    labels: [String; 2],
    duration: f64,
    values: (f64, f64),
    shortest: f64,
    playhead: Option<f64>,
    peaks: Vec<f32>,
    frames: Vec<Picture>,
    format: Option<Words>,
    dragging: bool,
    disabled: bool,
    on_event: Option<Handler<S, RangeSliderEvent>>,
}

impl<S: 'static> TrimSlider<S> {
    /// A trimmer of `duration` seconds whose ends are named `start` and `end`.
    pub fn new(
        key: impl Into<Key>,
        start: impl Into<String>,
        end: impl Into<String>,
        duration: f64,
    ) -> TrimSlider<S> {
        TrimSlider {
            key: key.into(),
            labels: [start.into(), end.into()],
            duration,
            values: (0.0, duration),
            shortest: 0.0,
            playhead: None,
            peaks: Vec::new(),
            frames: Vec::new(),
            format: None,
            dragging: false,
            disabled: false,
            on_event: None,
        }
    }

    /// The part that is kept, in seconds.
    pub fn values(mut self, start: f64, end: f64) -> Self {
        self.values = (start, end);
        self
    }

    /// The shortest part that can be kept, in seconds.
    pub fn shortest(mut self, secs: f64) -> Self {
        self.shortest = secs;
        self
    }

    /// A line where playback is.
    pub fn playhead(mut self, secs: f64) -> Self {
        self.playhead = Some(secs);
        self
    }

    /// Loudness from 0 to 1 along the whole sound, drawn as bars.
    pub fn peaks(mut self, peaks: impl IntoIterator<Item = f32>) -> Self {
        self.peaks = peaks.into_iter().collect();
        self
    }

    /// Frames along the whole film, side by side (the first 24).
    pub fn frames(mut self, frames: impl IntoIterator<Item = Picture>) -> Self {
        self.frames = frames.into_iter().take(MAX_FRAMES).collect();
        self
    }

    /// The words for a time in seconds (`m:ss` unless said).
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// What happened to an end.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, RangeSliderEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Shows and changes the model `get` finds in the state.
    pub fn bind(
        mut self,
        model: &RangeSliderModel,
        get: fn(&mut S) -> &mut RangeSliderModel,
    ) -> Self {
        self.values = (model.start(), model.end());
        self.dragging = model.dragging();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dur = if self.duration.is_finite() {
            self.duration.clamp(1.0, 1e9)
        } else {
            1.0
        };
        let scale = Scale::new(0.0, dur, 0.1);
        let short = if self.shortest.is_finite() {
            self.shortest.clamp(0.0, dur)
        } else {
            0.0
        };
        let lo = scale.snap(self.values.0).min(dur - short);
        let hi = scale.snap(self.values.1).max(lo + short).min(dur);
        let (f_lo, f_hi) = (scale.frac(lo), scale.frac(hi));
        let say = |v: f64| match &self.format {
            Some(f) => f(v),
            None => clock(v),
        };
        let tall = scaled(t, 56.0);

        let mut content = row()
            .absolute()
            .start(0.0)
            .w_full()
            .top(0.0)
            .h(tall)
            .align(Align::Center)
            .clip()
            .a11y_hidden(true);
        if self.frames.is_empty() {
            let n = self.peaks.len().min(MAX_PEAKS);
            content = content.pad_xy(4.0, 0.0).gap(2.0);
            for i in 0..n {
                // Each bar is the loudest of its stretch.
                let len = self.peaks.len();
                let (from, to) = (i * len / n, ((i + 1) * len / n).max(i * len / n + 1));
                let amp = self.peaks[from..to].iter().copied().fold(0.0, f32::max);
                let mid = (i as f32 + 0.5) / n as f32;
                content = content.child(
                    el().grow(1.0)
                        .w(0.0)
                        .h((amp.clamp(0.0, 1.0) * (tall - 16.0)).max(2.0))
                        .radius(t.radii.pill)
                        .fill(if mid >= f_lo && mid <= f_hi {
                            c.accent
                        } else {
                            c.text_faint
                        }),
                );
            }
        } else {
            for frame in &self.frames {
                content = content.child(image(frame).fit(ImageFit::Cover).grow(1.0).w(0.0).h(tall));
            }
        }
        let dim = |from: f32, share: f32| {
            el().absolute()
                .start_frac(from)
                .top(0.0)
                .w_frac(share)
                .h(tall)
                .fill(c.sunken.with_alpha(0.65))
        };
        let edge = |top: f32| {
            el().absolute()
                .start_frac(f_lo)
                .top(top)
                .w_frac(f_hi - f_lo)
                .h(3.0)
                .fill(c.accent)
        };
        let mut track = el()
            .margin_xy(GRIP, 0.0)
            .h(tall)
            .child(
                el().absolute()
                    .start(0.0)
                    .w_full()
                    .top(0.0)
                    .h(tall)
                    .fill(c.sunken),
            )
            .child(content)
            .child(dim(0.0, f_lo))
            .child(dim(f_hi, 1.0 - f_hi))
            .child(edge(0.0))
            .child(edge(tall - 3.0));
        if let Some(p) = self.playhead {
            track = track.child(
                el().absolute()
                    .start_frac(scale.frac(p))
                    .margin_start(-1.0)
                    .top(4.0)
                    .size(2.0, tall - 8.0)
                    .radius(1.0)
                    .fill(c.text_strong),
            );
        }
        let keys = [
            Key::from(format!("{}:start", self.key)),
            Key::from(format!("{}:end", self.key)),
        ];
        let ends = [
            (RangeHandle::Start, lo, f_lo, -GRIP, 0.0, hi - short),
            (RangeHandle::End, hi, f_hi, 0.0, lo + short, dur),
        ];
        for (i, (handle, value, frac, shift, min, max)) in ends.into_iter().enumerate() {
            let outer = t.radii.small;
            // Rounded on its outer side only; the row mirrors with the reading direction.
            let grip = el()
                .key(keys[i].clone())
                .absolute()
                .start_frac(frac)
                .margin_start(shift)
                .top(0.0)
                .size(GRIP, tall)
                .radius(outer)
                .fill(c.accent)
                .center()
                .cursor(Cursor::ResizeX)
                .child(el().size(2.0, 18.0).radius(1.0).fill(c.on_accent));
            track = track.child(slider_node(
                t,
                grip,
                self.labels[i].clone(),
                Node {
                    scale: Scale {
                        min,
                        max,
                        step: 0.1,
                    },
                    value,
                    words: say(value),
                    disabled: self.disabled,
                    dragging: self.dragging,
                    emit: handle_of(&self.on_event, handle),
                },
            ));
        }
        let surface = col().child(track);
        let surface = if self.disabled {
            surface.cursor(Cursor::NotAllowed)
        } else {
            drag_pair(surface, keys, (lo, hi), self.on_event.clone(), move |ev| {
                scale.at(along(ev, GRIP))
            })
        };
        let small = |words: String| {
            text(words)
                .tabular_nums()
                .font_size(t.text.sm.size)
                .color(c.text_muted)
        };
        col()
            .key(self.key.clone())
            .min_w(200.0)
            .gap(t.spacing.s2)
            .opacity(if self.disabled { 0.5 } else { 1.0 })
            .child(surface)
            .child(
                row()
                    .justify(Justify::SpaceBetween)
                    .margin_xy(GRIP, 0.0)
                    .a11y_hidden(true)
                    .child(small(say(lo)))
                    .child(
                        small(say(hi - lo))
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(small(say(hi))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapters_cut_the_whole_length() {
        let c = [Chapter::new(30.0, "b"), Chapter::new(99.0, "gone")];
        assert_eq!(stretches(&c, 60.0), [(0.0, 30.0, ""), (30.0, 60.0, "b")]);
        assert_eq!(stretches(&[], 60.0), [(0.0, 60.0, "")]);
    }
}
