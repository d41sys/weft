//! Interactive mirrored audio [`Waveform`] scrubber (inspired by Ableton, Wavesurfer.js & Voice
//! Memos): displays normalized amplitude bars with played/unplayed accent split, click/drag
//! seeking, playhead bar, and elapsed/duration readout.

use std::rc::Rc;

use weft::{
    Act, Align, Cursor, Cx, DragEvent, El, Family, Key, KeyEvent, Role, col, el, row, text,
};

use crate::look::{Handler, pressable};

/// Interactive mirrored audio waveform timeline scrubber.
pub struct Waveform<S> {
    key: Key,
    label: String,
    peaks: Vec<f32>,
    progress: f32,
    height: f32,
    duration_secs: Option<f32>,
    on_seek: Option<Handler<S, f32>>,
}

impl<S: 'static> Waveform<S> {
    /// Creates a waveform visualizer from normalized `peaks` (`0.0..=1.0`) and `progress`
    /// (`0.0..=1.0`).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        peaks: impl IntoIterator<Item = f32>,
        progress: f32,
    ) -> Waveform<S> {
        Waveform {
            key: key.into(),
            label: label.into(),
            peaks: peaks.into_iter().map(|p| p.clamp(0.05, 1.0)).collect(),
            progress: progress.clamp(0.0, 1.0),
            height: 52.0,
            duration_secs: None,
            on_seek: None,
        }
    }

    /// Sets the waveform track height in logical px (default `52.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(28.0, 120.0);
        self
    }

    /// Sets total clip duration in seconds for `MM:SS / MM:SS` timecode display.
    pub fn duration_secs(mut self, secs: f32) -> Self {
        self.duration_secs = Some(secs.max(0.0));
        self
    }

    /// Called with normalized seek position (`0.0..=1.0`) when dragged or stepped via arrow keys.
    pub fn on_seek(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_seek = Some(Rc::new(f));
        self
    }

    /// Builds the waveform element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let count = self.peaks.len().max(1);
        let h = self.height;

        let mut bars = row()
            .key(self.key)
            .role(Role::Slider)
            .label(self.label)
            .value_text(format!("{:.0}%", self.progress * 100.0))
            .w_full()
            .h(h)
            .pad_xy(8.0, 6.0)
            .gap(2.5)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .cursor(Cursor::Pointer);

        let max_bar_h = (h - 14.0).max(12.0);
        for (i, amp) in self.peaks.into_iter().enumerate() {
            let frac = (i as f32 + 0.5) / count as f32;
            let played = frac <= self.progress;
            let bh = (amp * max_bar_h).max(4.0);
            bars = bars.child(el().w(0.0).grow(1.0).h(bh).radius(2.0).fill(if played {
                c.accent
            } else {
                c.line_strong
            }));
        }

        if let Some(cb) = self.on_seek {
            let cb_d = Rc::clone(&cb);
            let cur = self.progress;
            bars = bars
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let p = (ev.at.x / ev.size.w.max(1.0)).clamp(0.0, 1.0);
                    cb_d(s, a, p);
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let step = if ev.mods.shift { 0.1 } else { 0.05 };
                    let next = match ev.key.as_str() {
                        "ArrowRight" => (cur + step).clamp(0.0, 1.0),
                        "ArrowLeft" => (cur - step).clamp(0.0, 1.0),
                        "Home" => 0.0,
                        "End" => 1.0,
                        _ => return false,
                    };
                    cb(s, a, next);
                    true
                });
        }

        let mut out = col().w_full().gap(5.0).child(pressable(t, bars, false));
        if let Some(dur) = self.duration_secs {
            let cur_s = dur * self.progress;
            out = out.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(fmt_mmss(cur_s))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        text(fmt_mmss(dur))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );
        }
        out
    }
}

/// Formats seconds as `MM:SS`.
pub fn fmt_mmss(secs: f32) -> String {
    let total = secs.max(0.0).round() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_mmss_formats_minutes_and_seconds() {
        assert_eq!(fmt_mmss(0.0), "00:00");
        assert_eq!(fmt_mmss(75.0), "01:15");
        assert_eq!(fmt_mmss(185.2), "03:05");
    }
}
