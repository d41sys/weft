//! A level meter in segments that holds its highest level for a moment.

use weft::{Align, ColorExt, Cx, El, Key, Role, col, el, row, text};

use super::{Words, groove};
use crate::look::scaled;
use std::rc::Rc;

/// Seconds the highest level is held before it falls.
const HOLD: f32 = 1.2;
/// How much of the whole scale the held level falls in a second.
const FALL: f32 = 0.8;
/// The most channels of one meter.
const CHANNELS: usize = 16;

fn level(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The levels of a [`PeakMeter`] and the peaks it holds. Give it what is heard as it comes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeterModel {
    levels: Vec<f32>,
    /// For each channel the held peak and how long it has been held.
    peaks: Vec<(f32, f32)>,
}

impl MeterModel {
    /// A silent meter.
    pub fn new() -> MeterModel {
        MeterModel::default()
    }

    /// The levels heard now, one a channel, and the seconds since the last ones.
    pub fn push(&mut self, levels: impl IntoIterator<Item = f32>, secs: f32) {
        let secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
        self.levels = levels.into_iter().take(CHANNELS).map(level).collect();
        self.peaks.resize(self.levels.len(), (0.0, 0.0));
        for (&now, (peak, age)) in self.levels.iter().zip(&mut self.peaks) {
            *age += secs;
            if now >= *peak {
                (*peak, *age) = (now, 0.0);
            } else if *age > HOLD {
                *peak = (*peak - FALL * secs.min(*age - HOLD)).max(now);
            }
        }
    }

    /// The levels, 0 to 1.
    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    /// The held peak of channel `i`.
    pub fn peak(&self, i: usize) -> f32 {
        self.peaks.get(i).map_or(0.0, |p| p.0)
    }
}

/// How loud each channel is, in segments, with the recent peak left lit. It only shows: it is
/// a progress bar to assistive tools.
pub struct PeakMeter {
    key: Key,
    channels: Vec<String>,
    model: MeterModel,
    segments: usize,
    vertical: bool,
    length: f32,
    format: Option<Words>,
}

impl PeakMeter {
    /// A meter with a channel for each name.
    pub fn new(
        key: impl Into<Key>,
        channels: impl IntoIterator<Item = impl Into<String>>,
        model: &MeterModel,
    ) -> PeakMeter {
        PeakMeter {
            key: key.into(),
            channels: channels
                .into_iter()
                .take(CHANNELS)
                .map(Into::into)
                .collect(),
            model: model.clone(),
            segments: 24,
            vertical: false,
            length: 260.0,
            format: None,
        }
    }

    /// How many segments (24).
    pub fn segments(mut self, n: usize) -> Self {
        self.segments = n.clamp(4, 64);
        self
    }

    /// Columns that fill from the bottom.
    pub fn vertical(mut self, on: bool) -> Self {
        self.vertical = on;
        self
    }

    /// The length of the scale in px (260, or the height when upright).
    pub fn length(mut self, px: f32) -> Self {
        self.length = px;
        self
    }

    /// The words for a level of 0 to 1 (per cent unless said).
    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(f));
        self
    }

    /// The element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let n = self.segments;
        let length = self.length.clamp(64.0, 1200.0);
        let vertical = self.vertical;
        let lanes = self.channels.iter().enumerate().map(|(ch, name)| {
            let now = level(self.model.levels.get(ch).copied().unwrap_or(0.0));
            let peak = level(self.model.peak(ch));
            let held = (peak * n as f32).ceil() as usize;
            let words = match &self.format {
                Some(f) => f(f64::from(now)),
                None => format!("{:.0}%", now * 100.0),
            };
            let segment = |i: usize| {
                let mid = (i as f32 + 0.5) / n as f32;
                let ink = if mid > 0.88 {
                    c.danger
                } else if mid > 0.7 {
                    c.warning
                } else {
                    c.success
                };
                let lit = mid <= now || (held > 0 && i + 1 == held);
                let piece = el()
                    .key(format!("{}:{ch}:{i}", self.key))
                    .grow(1.0)
                    .radius(2.0)
                    .fill(if lit { ink } else { groove(t).mix(ink, 0.12) });
                if vertical {
                    piece.h(0.0).w(12.0)
                } else {
                    piece.w(0.0).h(10.0)
                }
            };
            let bar = if vertical {
                col().h(length).gap(2.0).children((0..n).rev().map(segment))
            } else {
                row().w(length).gap(2.0).children((0..n).map(segment))
            };
            let bar = bar
                .key(format!("{}:channel{ch}", self.key))
                .role(Role::ProgressBar)
                .label(name.clone())
                .range(f64::from(now), 0.0, 1.0, 0.01)
                .value_text(words);
            let tag = text(name.clone())
                .a11y_hidden(true)
                .font_size(t.text.xs.size)
                .color(c.text_muted);
            if vertical {
                col()
                    .align(Align::Center)
                    .gap(t.spacing.s1)
                    .child(bar)
                    .child(tag)
            } else {
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(tag.w(scaled(t, 20.0)))
                    .child(bar)
            }
        });
        let out = if vertical { row() } else { col() };
        out.key(self.key.clone())
            .gap(if vertical { t.spacing.s2 } else { t.spacing.s1 })
            .children(lanes)
    }
}

#[cfg(test)]
mod tests {
    use super::MeterModel;

    #[test]
    fn a_peak_is_held_and_then_falls_no_lower_than_the_level() {
        let mut m = MeterModel::new();
        m.push([0.9], 0.1);
        m.push([0.2], 0.5);
        assert_eq!(m.peak(0), 0.9);
        m.push([0.2], 1.0);
        assert!(m.peak(0) < 0.9 && m.peak(0) >= 0.2);
        m.push([0.2], 100.0);
        assert_eq!(m.peak(0), 0.2);
        m.push([f32::NAN], f32::INFINITY);
        assert_eq!(m.levels(), [0.0]);
    }
}
