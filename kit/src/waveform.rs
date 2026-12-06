//! Interactive mirrored audio [`Waveform`] scrubber (inspired by Ableton, Wavesurfer.js & Voice
//! Memos): optional play/pause button, normalized amplitude bars with played/unplayed accent
//! split, vertical playhead needle, center baseline hairline, drag/keyboard seeking, and
//! elapsed/duration timecode.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Builtin, Cursor, Cx, DragEvent, El, Family, Key, KeyEvent, Role, col, el,
    icon, row, text,
};

use crate::look::{Action, Handler, pressable, quick, slip_spring};

/// Interactive mirrored audio waveform timeline scrubber.
pub struct Waveform<S> {
    key: Key,
    label: String,
    peaks: Vec<f32>,
    progress: f32,
    height: f32,
    duration_secs: Option<f32>,
    playing: bool,
    on_toggle_play: Option<Action<S>>,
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
            height: 54.0,
            duration_secs: None,
            playing: false,
            on_toggle_play: None,
            on_seek: None,
        }
    }

    /// Sets the waveform track height in logical px (default `54.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(32.0, 120.0);
        self
    }

    /// Sets total clip duration in seconds for `MM:SS / MM:SS` timecode display.
    pub fn duration_secs(mut self, secs: f32) -> Self {
        self.duration_secs = Some(secs.max(0.0));
        self
    }

    /// Sets playback state for the optional integrated play/pause button.
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Renders an integrated circular Play / Pause button beside the waveform.
    pub fn on_toggle_play(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_play = Some(Rc::new(f));
        self
    }

    /// Called with normalized seek position (`0.0..=1.0`) when dragged, stepped via arrow keys,
    /// or adjusted via assistive tools.
    pub fn on_seek(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_seek = Some(Rc::new(f));
        self
    }

    /// Builds the waveform element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let count = self.peaks.len().max(1);
        let h = self.height;

        let mut bars = row()
            .key(self.key)
            .role(Role::Slider)
            .label(self.label)
            .range(f64::from(self.progress), 0.0, 1.0, 0.05)
            .value_text(format!("{:.0}%", self.progress * 100.0))
            .w(0.0)
            .grow(1.0)
            .h(h)
            .pad_xy(10.0, 6.0)
            .gap(2.5)
            .align(Align::Center)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .cursor(Cursor::Pointer)
            .child(
                // Subtle center baseline hairline
                el().absolute()
                    .left(10.0)
                    .right(10.0)
                    .top(h * 0.5 - 0.5)
                    .h(1.0)
                    .fill(c.line.with_alpha(0.65))
                    .a11y_hidden(true),
            );

        let max_bar_h = (h - 16.0).max(12.0);
        for (i, amp) in self.peaks.into_iter().enumerate() {
            let frac = (i as f32 + 0.5) / count as f32;
            let played = frac <= self.progress;
            let bh = (amp * max_bar_h).max(4.0);
            bars = bars.child(el().w(0.0).grow(1.0).h(bh).radius(2.0).fill(if played {
                c.accent
            } else {
                c.line_strong
                    .with_alpha(if t.scheme.is_dark() { 0.85 } else { 0.75 })
            }));
        }

        // Crisp vertical playhead needle aligned to `self.progress`
        let p = self.progress.clamp(0.0, 1.0);
        bars = bars.child(
            row()
                .absolute()
                .left(10.0)
                .right(10.0)
                .top(4.0)
                .bottom(4.0)
                .a11y_hidden(true)
                .child(el().key(format!("{key_str}:ph-pre")).w(0.0).grow(p))
                .child(
                    col()
                        .key(format!("{key_str}:ph"))
                        .w(2.0)
                        .h_full()
                        .align(Align::Center)
                        .animate(slip_spring())
                        .child(el().size(6.0, 4.0).radius(2.0).fill(c.accent))
                        .child(el().w(1.5).grow(1.0).fill(c.accent)),
                )
                .child(
                    el().key(format!("{key_str}:ph-post"))
                        .w(0.0)
                        .grow((1.0 - p).max(0.0)),
                ),
        );

        if let Some(cb) = self.on_seek {
            let cb_d = Rc::clone(&cb);
            let cb_a = Rc::clone(&cb);
            let cur = self.progress;
            bars = bars
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let pos = ((ev.at.x - 10.0) / (ev.size.w - 20.0).max(1.0)).clamp(0.0, 1.0);
                    cb_d(s, a, pos);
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
                })
                .on_adjust_with(move |s, a, adjust| {
                    let next = match adjust {
                        Adjust::Increment => cur + 0.05,
                        Adjust::Decrement => cur - 0.05,
                        Adjust::Set(v) if v.is_finite() => v as f32,
                        Adjust::Set(_) => return,
                    };
                    cb_a(s, a, next.clamp(0.0, 1.0));
                });
        }

        let mut track_row = row().w_full().align(Align::Center).gap(10.0);
        if let Some(toggle) = self.on_toggle_play {
            let btn = row()
                .key(format!("{key_str}:play"))
                .role(Role::Button)
                .label(if self.playing { "Pause" } else { "Play" })
                .size(34.0, 34.0)
                .shrink(0.0)
                .radius(17.0)
                .fill(c.accent)
                .hover_fill(c.accent_hover)
                .pressed_fill(crate::look::held_surface(t, c.accent))
                .pressed_scale(0.94)
                .animate(quick(t))
                .center()
                .child(
                    icon(if self.playing {
                        Builtin::Pause
                    } else {
                        Builtin::Play
                    })
                    .size(14.0)
                    .color(c.on_accent)
                    .el(),
                )
                .on_press_with(move |s, a| toggle(s, a));
            track_row = track_row.child(pressable(t, btn, false));
        }
        track_row = track_row.child(pressable(t, bars, false));

        let mut out = col().w_full().gap(5.0).child(track_row);
        if let Some(dur) = self.duration_secs {
            let cur_s = dur * self.progress;
            let rem_s = (dur - cur_s).max(0.0);
            out = out.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(fmt_mmss(cur_s))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("-{} / {}", fmt_mmss(rem_s), fmt_mmss(dur)))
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
