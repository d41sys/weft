//! Interactive mirrored audio [`Waveform`] scrubber: optional play/pause button, thin rounded
//! amplitude bars split into played (accent) and still to play, a playhead that glides,
//! drag/keyboard seeking, and elapsed/duration timecode. While it plays the bars move with a
//! live amplitude, on the renderer's clock.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Adjust, Align, Builtin, Cursor, Cx, DragEvent, El, Family, Key, KeyEvent, Repeat, Role,
    col, el, row, text,
};

use crate::breakpoint::Layout;
use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::look::{Action, Handler, pressable, quick, slip_spring};

/// Px of track per bar when the bar count follows the width: a 2.5 px bar and its gap.
const PITCH: f32 = 6.0;

/// Interactive mirrored audio waveform timeline scrubber.
pub struct Waveform<S> {
    key: Key,
    label: String,
    peaks: Vec<f32>,
    progress: f32,
    height: f32,
    bars: Option<usize>,
    width_hint: Option<f32>,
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
            height: 44.0,
            bars: None,
            width_hint: None,
            duration_secs: None,
            playing: false,
            on_toggle_play: None,
            on_seek: None,
        }
    }

    /// Sets the waveform track height in logical px (default `44.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.clamp(32.0, 120.0);
        self
    }

    /// How many bars to draw. By default one bar every 6 px of the width the waveform has
    /// (see [`Waveform::width_hint`]); the peaks are pooled down to it, keeping each stretch's
    /// loudest. Fewer peaks than bars draw one bar each.
    pub fn bars(mut self, n: usize) -> Self {
        self.bars = Some(n.clamp(8, 256));
        self
    }

    /// The width the waveform has, in logical px, for its bar count: the window's by default,
    /// which is right for one that spans the page. Give the width of the pane it is in when it
    /// is narrower.
    pub fn width_hint(mut self, px: f32) -> Self {
        self.width_hint = Some(px.max(0.0));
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
        let wanted = self.bars.unwrap_or_else(|| {
            let button = if self.on_toggle_play.is_some() {
                50.0
            } else {
                0.0
            };
            let track = Layout::of_hint(cx, self.width_hint).width() - 20.0 - button;
            ((track / PITCH) as usize).clamp(8, 256)
        });
        let peaks = resample(&self.peaks, wanted);
        let count = peaks.len();
        let h = self.height;
        // The bars breathe while it plays (on the renderer's clock); they are keyed by the
        // playing so a new play starts them.
        let live = self.playing && !cx.reduced_motion();

        let mut bars = card_frame(
            t,
            CardStyle::Sunken,
            row()
                .key(self.key)
                .role(Role::Slider)
                .label(self.label)
                .range(f64::from(self.progress), 0.0, 1.0, 0.05)
                .value_text(format!("{:.0}%", self.progress * 100.0))
                .w(0.0)
                .grow(1.0)
                .h(h)
                .pad_xy(10.0, 6.0)
                .align(Align::Center)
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
                ),
        );

        let max_bar_h = (h - 16.0).max(12.0);
        let unplayed = c
            .line_strong
            .with_alpha(if t.scheme.is_dark() { 0.85 } else { 0.75 });
        for (i, amp) in peaks.into_iter().enumerate() {
            let frac = (i as f32 + 0.5) / count as f32;
            let played = frac <= self.progress;
            let bh = (amp * max_bar_h).max(3.0);
            let mut bar = el()
                .key(format!("{key_str}:bar:{i}:{}", u8::from(live)))
                .w(2.5)
                .h(bh)
                .radius(t.radii.pill)
                .fill(if played { c.accent } else { unplayed })
                .animate(quick(t));
            if live {
                // Each bar on its own beat, so together they read as sound and not a pulse.
                let beat = 0.28 + (i * 7 % 11) as f32 * 0.035;
                bar = bar.enter(
                    Transition::new(Motion::ease(beat).repeat(Repeat::Forever, true))
                        .scale(0.55 + 0.25 * amp),
                );
            }
            // Each bar is centred in an equal share of the track, however wide it is.
            bars = bars.child(el().w(0.0).grow(1.0).center().child(bar));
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
                        .child(el().size(6.0, 4.0).radius(t.radii.pill).fill(c.accent))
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
                    cb_d(s, a, if ev.rtl { 1.0 - pos } else { pos });
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let step = if ev.mods.shift { 0.1 } else { 0.05 };
                    // The arrow toward the end of the line moves on, in either direction.
                    let step = if a.rtl() { -step } else { step };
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
            let btn = IconButton::new(
                format!("{key_str}:play"),
                if self.playing { "Pause" } else { "Play" },
                if self.playing {
                    Builtin::Pause
                } else {
                    Builtin::Play
                },
            )
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Medium)
            .on_press(move |s, a| toggle(s, a))
            .build(cx);
            track_row = track_row.child(btn);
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

/// `peaks` as at most `n` bars: each stretch's loudest when there are more peaks than bars, one
/// bar each when there are fewer (nothing is made up between them).
fn resample(peaks: &[f32], n: usize) -> Vec<f32> {
    let len = peaks.len();
    if len == 0 {
        return vec![0.05; n];
    }
    if len <= n {
        return peaks.to_vec();
    }
    (0..n)
        .map(|j| {
            let (a, b) = (j * len / n, ((j + 1) * len / n).max(j * len / n + 1));
            peaks[a..b].iter().copied().fold(0.0, f32::max)
        })
        .collect()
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

    #[test]
    fn resample_keeps_the_loudest_and_never_makes_up_peaks() {
        let pooled = resample(&[0.1, 0.9, 0.2, 0.3], 2);
        assert_eq!(pooled, vec![0.9, 0.3]);
        assert_eq!(resample(&[0.0, 1.0], 3), vec![0.0, 1.0]);
        assert_eq!(resample(&[], 4).len(), 4);
    }
}
