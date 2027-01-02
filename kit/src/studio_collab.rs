//! Studio, media, and collaborative desktop components:
//! [`Scrubber`], [`PhotoViewer`], [`PeerCursor`], [`PeerCursorStage`], and [`MediaLibrary`].
//!
//! Every component settles strictly to `0 Hz` idle CPU (no unconditional `cx.phase` loops) and
//! guards all numeric coordinates, dimensions, and timecodes against `NaN` / non-finite inputs.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Cap, ColorExt, Cursor, Cx, Direction, DragEvent, DragPhase, El, Family,
    Join, Justify, Key, KeyEvent, Path, Placement, Point, Rect, Role, col, el, icon, overlay, path,
    row, text,
};

use crate::board::finite_f32;
use crate::breakpoint::{is_narrow, row_or_wrap};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{Card, CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::effects::FRAME;
use crate::look::{
    Action, Handler, Press, Pressing, dialog_enter, dialog_exit, mark_border, pressable, quick,
    scrim_for, slip_spring, tone_color, tone_ink, tone_tint, whole_percent,
};
use crate::progress::ProgressBar;
use crate::search::{SearchBar, fuzzy_match};
use crate::segment_track::{Segment, SegmentTrack};
use crate::tag::Tag;
use crate::tag::TagSize;

/// Sanitizes an `f64`, replacing `NaN` or infinite values with `fallback`.
#[inline]
fn finite_f64(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v } else { fallback }
}

/// Renders a crisp, theme-aware vector preview artwork inside media/photo/OG cards.
fn vector_art_banner<S>(
    cx: &Cx,
    w: f32,
    h: f32,
    tone: Tone,
    variant: usize,
    glyph: Option<Builtin>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    let accent = tone_color(t, tone);
    let bg = if dark {
        c.sunken.mix(accent, 0.14)
    } else {
        c.sunken.mix(accent, 0.08)
    };
    let line_a = accent.with_alpha(if dark { 0.45 } else { 0.35 });
    let line_b = c.line_strong.with_alpha(if dark { 0.55 } else { 0.45 });
    let fill_soft = accent.with_alpha(if dark { 0.22 } else { 0.14 });

    let vb = Rect::new(0.0, 0.0, w.max(40.0), h.max(24.0));
    let vw = vb.w;
    let vh = vb.h;

    let mut shape = Path::new();
    let mut strokes = Path::new();
    match variant % 4 {
        0 => {
            // Layered mountain / horizon wave
            shape.move_to(Point::new(0.0, vh));
            shape.line_to(Point::new(0.0, vh * 0.66));
            shape.line_to(Point::new(vw * 0.28, vh * 0.38));
            shape.line_to(Point::new(vw * 0.54, vh * 0.62));
            shape.line_to(Point::new(vw * 0.78, vh * 0.28));
            shape.line_to(Point::new(vw, vh * 0.52));
            shape.line_to(Point::new(vw, vh));
            shape.close();

            strokes.move_to(Point::new(0.0, vh * 0.66));
            strokes.line_to(Point::new(vw * 0.28, vh * 0.38));
            strokes.line_to(Point::new(vw * 0.54, vh * 0.62));
            strokes.line_to(Point::new(vw * 0.78, vh * 0.28));
            strokes.line_to(Point::new(vw, vh * 0.52));
            strokes.arc(
                Point::new(vw * 0.20, vh * 0.28),
                (vh * 0.11).clamp(5.0, 14.0),
                (vh * 0.11).clamp(5.0, 14.0),
                0.0,
                std::f32::consts::TAU,
            );
        }
        1 => {
            // Architectural concentric grid arcs
            let cx_p = vw * 0.72;
            let cy_p = vh * 0.56;
            for r in [vh * 0.22, vh * 0.42, vh * 0.64] {
                strokes.arc(Point::new(cx_p, cy_p), r, r, 0.0, std::f32::consts::TAU);
            }
            shape.move_to(Point::new(vw * 0.10, vh * 0.74));
            shape.line_to(Point::new(vw * 0.42, vh * 0.26));
            shape.line_to(Point::new(vw * 0.56, vh * 0.74));
            shape.close();
        }
        2 => {
            // Studio signal / waveform ribbons
            shape.move_to(Point::new(0.0, vh * 0.76));
            shape.line_to(Point::new(vw * 0.22, vh * 0.48));
            shape.line_to(Point::new(vw * 0.46, vh * 0.66));
            shape.line_to(Point::new(vw * 0.70, vh * 0.30));
            shape.line_to(Point::new(vw, vh * 0.44));
            shape.line_to(Point::new(vw, vh));
            shape.line_to(Point::new(0.0, vh));
            shape.close();

            for i in 1..=3 {
                let y = vh * (0.24 * i as f32);
                strokes.move_to(Point::new(vw * 0.08, y));
                strokes.line_to(Point::new(vw * 0.92, y));
            }
        }
        _ => {
            // Isometric card geometry
            shape.move_to(Point::new(vw * 0.50, vh * 0.18));
            shape.line_to(Point::new(vw * 0.80, vh * 0.46));
            shape.line_to(Point::new(vw * 0.50, vh * 0.80));
            shape.line_to(Point::new(vw * 0.20, vh * 0.46));
            shape.close();

            strokes.move_to(Point::new(vw * 0.50, vh * 0.18));
            strokes.line_to(Point::new(vw * 0.50, vh * 0.80));
            strokes.move_to(Point::new(vw * 0.20, vh * 0.46));
            strokes.line_to(Point::new(vw * 0.80, vh * 0.46));
        }
    }

    let mut frame = el()
        .w_full()
        .h(vh)
        .fill(bg)
        .clip()
        .child(
            path(shape)
                .view_box(vb)
                .absolute()
                .left(0.0)
                .top(0.0)
                .w_full()
                .h_full()
                .path_fill(fill_soft)
                .a11y_hidden(true),
        )
        .child(
            path(strokes)
                .view_box(vb)
                .absolute()
                .left(0.0)
                .top(0.0)
                .w_full()
                .h_full()
                .path_stroke(line_a, 1.5)
                .stroke_cap(Cap::Round)
                .stroke_join(Join::Round)
                .a11y_hidden(true),
        )
        .child(
            el().absolute()
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .h(1.0)
                .fill(line_b)
                .a11y_hidden(true),
        );

    if let Some(g) = glyph {
        frame = frame.child(
            el().absolute()
                .left(0.0)
                .top(0.0)
                .w_full()
                .h_full()
                .center()
                .a11y_hidden(true)
                .child(
                    el().size(34.0, 34.0)
                        .radius(t.radii.pill)
                        .fill(c.raised.with_alpha(if dark { 0.88 } else { 0.92 }))
                        .border(1.0, accent.with_alpha(0.55))
                        .center()
                        .child(icon(g).size(16.0).color(tone_ink(t, tone)).el()),
                ),
        );
    }

    frame
}

// ---------------------------------------------------------------------------
// 1. Scrubber + ScrubberTrack + ScrubberBlock + fmt_timecode
// ---------------------------------------------------------------------------

/// Formats a millisecond timestamp as `MM:SS.ff` (minutes, seconds, centiseconds `00..99`).
///
/// Non-finite (`NaN`, `inf`, `-inf`) and negative values clamp cleanly to `"00:00.00"`.
pub fn fmt_timecode(ms: f64) -> String {
    let clamped = finite_f64(ms, 0.0).max(0.0);
    // Cap at 999 minutes so formatting never overflows u64 on huge finite floats.
    let total_cs = (clamped / 10.0).floor().min(5_999_999.0) as u64;
    let cs = total_cs % 100;
    let total_secs = total_cs / 100;
    let secs = total_secs % 60;
    let mins = total_secs / 60;
    format!("{mins:02}:{secs:02}.{cs:02}")
}

/// One time-positioned clip or keyframe block on a [`ScrubberTrack`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScrubberBlock {
    /// Stable identifier passed back to `on_select_block`.
    pub id: String,
    /// Short clip label displayed inside the block.
    pub label: String,
    /// Clip start timestamp in milliseconds (`>= 0.0`).
    pub start_ms: f64,
    /// Clip end timestamp in milliseconds (`>= start_ms`).
    pub end_ms: f64,
    /// Semantic tone tinting the block fill and border.
    pub tone: Tone,
}

impl ScrubberBlock {
    /// Creates a finite-guarded timeline clip block over `[start_ms, end_ms]`.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        start_ms: f64,
        end_ms: f64,
    ) -> ScrubberBlock {
        let s = finite_f64(start_ms, 0.0).max(0.0);
        let e = finite_f64(end_ms, s).max(s);
        ScrubberBlock {
            id: id.into(),
            label: label.into(),
            start_ms: s,
            end_ms: e,
            tone: Tone::Accent,
        }
    }

    /// Sets the semantic color tone for this clip block.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// One horizontal track lane (e.g. Video, Audio, Captions) inside a [`Scrubber`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScrubberTrack {
    /// Stable track identifier.
    pub id: String,
    /// Track display label shown in the left gutter.
    pub label: String,
    /// Optional vector icon rendered beside the track label.
    pub icon: Option<Builtin>,
    /// Whether this track is muted / dimmed.
    pub muted: bool,
    /// Clips positioned along this track.
    pub blocks: Vec<ScrubberBlock>,
}

impl ScrubberTrack {
    /// Creates a timeline track with `blocks`.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        blocks: impl IntoIterator<Item = ScrubberBlock>,
    ) -> ScrubberTrack {
        ScrubberTrack {
            id: id.into(),
            label: label.into(),
            icon: None,
            muted: false,
            blocks: blocks.into_iter().collect(),
        }
    }

    /// Sets a leading vector icon for the track header.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Marks the track muted (dimmed clips).
    pub fn muted(mut self, on: bool) -> Self {
        self.muted = on;
        self
    }
}

/// What a [`Scrubber`] keeps between frames: where the pointer hovers over the ruler, and how
/// fast a drag is going, for its throw. Keep one in the state and bind the scrubber to it
/// ([`Scrubber::bind`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrubberModel {
    /// The share of the ruler's window under the pointer.
    hover: Option<f32>,
    /// Whether a drag is under way: a timer runs the clock only then.
    dragging: bool,
    /// Seconds since the drag began.
    clock: f32,
    /// Where the drag was at the last move that came on a later frame than the one before,
    /// px, and when.
    last_x: f32,
    last_at: f32,
    /// How fast the drag went over its last moves, px a second.
    speed: f32,
    /// Where the part of the time shown began when the drag did, ms: it stays there until the
    /// drag ends, so that the time under a still pointer does not change.
    window: f64,
}
impl ScrubberModel {
    /// A scrubber with nothing under the pointer.
    pub fn new() -> ScrubberModel {
        ScrubberModel::default()
    }

    /// The share of the ruler's window under the pointer, `0..=1`, if it is over the ruler.
    pub fn hover(&self) -> Option<f32> {
        self.hover
    }
}

/// A [`ScrubberModel`] and how to find it in the state.
type ScrubberBind<S> = (ScrubberModel, fn(&mut S) -> &mut ScrubberModel);

/// The height of the ruler, px.
const RULER_H: f32 = 26.0;
/// Zones the ruler is cut into to tell where the pointer hovers.
const HOVER_ZONES: usize = 96;
/// Px within which a seek is pulled onto a tick or the edge of a clip.
const SNAP_PX: f32 = 6.0;
/// Seconds' worth of its speed a thrown drag carries on when let go.
const THROW: f32 = 0.12;
/// A throw shorter than this, px, is a drag let go at rest: it does not carry on.
const THROW_MIN: f32 = 2.0;
/// Seconds over which the speed of a drag fades once the pointer stops before it is let go.
const THROW_FADE: f32 = 0.05;
/// Ms one arrow key moves the playhead (Shift moves a tick, Alt to the next clip edge).
const FINE_STEP_MS: f64 = 100.0;

/// `ms` pulled onto the nearest of `marks` within `reach` ms, or as it is.
pub fn scrub_snap(ms: f64, marks: &[f64], reach: f64) -> f64 {
    marks
        .iter()
        .copied()
        .filter(|m| (m - ms).abs() <= reach)
        .min_by(|a, b| (a - ms).abs().total_cmp(&(b - ms).abs()))
        .unwrap_or(ms)
}

/// The nearest of `marks` past `ms` toward the end (`forward`) or the start, if any.
fn next_mark(ms: f64, marks: &[f64], forward: bool) -> Option<f64> {
    let past = marks.iter().copied();
    if forward {
        past.filter(|&m| m > ms + 0.5).min_by(f64::total_cmp)
    } else {
        past.filter(|&m| m < ms - 0.5).max_by(f64::total_cmp)
    }
}

/// Seeks to `ms`, kept within `0..=dur`; a key that seeks is handled.
fn seek<S>(on_seek: &Handler<S, f64>, s: &mut S, a: &mut Act, ms: f64, dur: f64) -> bool {
    on_seek(s, a, ms.clamp(0.0, dur));
    true
}

/// Multi-track time-positioned clip/keyframe timeline scrubber with proportional time ruler,
/// playhead needle, `1×` / `2×` zoom controls, clip selection, and click/drag/keyboard seeking.
///
/// A seek is pulled onto a tick of the ruler or the edge of a clip when it lands within a few
/// px of one. The ruler's keys: an arrow steps 100 ms, Shift with it a tick, Alt with it to the
/// next clip edge, Page Up and Page Down a tenth, Home and End the ends. Bound to a
/// [`ScrubberModel`], a drag that is thrown carries on past where it was let go, the playhead
/// springing there, and the ruler shows the time under the pointer.
pub struct Scrubber<S> {
    key: Key,
    label: String,
    duration_ms: f64,
    playhead_ms: f64,
    zoom: f32,
    playing: bool,
    selected_block: Option<String>,
    tracks: Vec<ScrubberTrack>,
    on_seek: Option<Handler<S, f64>>,
    on_select_block: Option<Handler<S, String>>,
    on_zoom: Option<Handler<S, f32>>,
    on_toggle_play: Option<Action<S>>,
    bind: Option<ScrubberBind<S>>,
}

impl<S: 'static> Scrubber<S> {
    /// Creates a multi-track timeline scrubber over `0..=duration_ms` with `playhead_ms`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        duration_ms: f64,
        playhead_ms: f64,
        tracks: impl IntoIterator<Item = ScrubberTrack>,
    ) -> Scrubber<S> {
        let dur = finite_f64(duration_ms, 10_000.0).max(100.0);
        let ph = finite_f64(playhead_ms, 0.0).clamp(0.0, dur);
        Scrubber {
            key: key.into(),
            label: label.into(),
            duration_ms: dur,
            playhead_ms: ph,
            zoom: 1.0,
            playing: false,
            selected_block: None,
            tracks: tracks.into_iter().collect(),
            on_seek: None,
            on_select_block: None,
            on_zoom: None,
            on_toggle_play: None,
            bind: None,
        }
    }

    /// Keeps the hover and the throw of a drag in `model`, which `get` finds in the state.
    pub fn bind(mut self, model: &ScrubberModel, get: fn(&mut S) -> &mut ScrubberModel) -> Self {
        self.bind = Some((*model, get));
        self
    }

    /// Sets the timeline zoom factor (`1.0` for `1×`, `2.0` for `2×`).
    pub fn zoom(mut self, factor: f32) -> Self {
        self.zoom = finite_f32(factor, 1.0).clamp(1.0, 4.0);
        self
    }

    /// Sets playback state for the optional play/pause transport button.
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Highlights the clip block matching `block_id`.
    pub fn selected_block(mut self, block_id: Option<String>) -> Self {
        self.selected_block = block_id;
        self
    }

    /// Called with the new playhead timestamp in milliseconds on ruler click/drag or arrow keys.
    pub fn on_seek(mut self, f: impl Fn(&mut S, &mut Act, f64) + 'static) -> Self {
        self.on_seek = Some(Rc::new(f));
        self
    }

    /// Called with `block.id` when the user selects a clip block.
    pub fn on_select_block(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select_block = Some(Rc::new(f));
        self
    }

    /// Called when the user switches the timeline zoom factor (`1.0` or `2.0`).
    pub fn on_zoom(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_zoom = Some(Rc::new(f));
        self
    }

    /// Renders an integrated Play/Pause transport button calling `f`.
    pub fn on_toggle_play(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_play = Some(Rc::new(f));
        self
    }

    /// Builds the multi-track scrubber element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let dur = self.duration_ms;
        let ph = self.playhead_ms;
        let zoom = f64::from(self.zoom);

        // Visible window [win_start, win_end] centered near playhead when zoomed in.
        let win_span = (dur / zoom).max(100.0);
        let win_start = match &self.bind {
            Some((m, _)) if m.dragging => m.window,
            _ => ph - win_span * 0.5,
        }
        .clamp(0.0, (dur - win_span).max(0.0));
        let win_end = (win_start + win_span).min(dur);
        let eff_span = (win_end - win_start).max(1.0);
        let ph_frac = ((ph - win_start) / eff_span).clamp(0.0, 1.0) as f32;

        // Top transport & zoom header bar
        let mut header = row_or_wrap(is_narrow(cx))
            .w_full()
            .align(Align::Center)
            .gap(8.0);
        if let Some(toggle) = self.on_toggle_play {
            header = header.child(
                IconButton::new(
                    format!("{k}:play"),
                    if self.playing { "Pause" } else { "Play" },
                    if self.playing {
                        Builtin::Pause
                    } else {
                        Builtin::Play
                    },
                )
                .variant(ButtonVariant::Primary)
                .size(ButtonSize::Compact)
                .on_press(move |s, a| toggle(s, a))
                .build(cx),
            );
        }

        header = header
            .child(
                text(self.label.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                row()
                    .pad_xy(8.0, 3.0)
                    .radius(t.radii.small)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(
                        text(format!("{} / {}", fmt_timecode(ph), fmt_timecode(dur)))
                            .key(format!("{k}:timecode"))
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    ),
            )
            .child(el().grow(1.0));

        // Step seek buttons for precise keyboard/scripted seeking
        if let Some(on_seek) = &self.on_seek {
            let s_prev = Rc::clone(on_seek);
            let s_next = Rc::clone(on_seek);
            let step_ms = (dur * 0.1).max(500.0);
            header = header
                .child(
                    IconButton::new(
                        format!("{k}:seek-back"),
                        "Step backward",
                        Builtin::ChevronLeft,
                    )
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| s_prev(s, a, (ph - step_ms).clamp(0.0, dur)))
                    .build(cx),
                )
                .child(
                    IconButton::new(
                        format!("{k}:seek-fwd"),
                        "Step forward",
                        Builtin::ChevronRight,
                    )
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| s_next(s, a, (ph + step_ms).clamp(0.0, dur)))
                    .build(cx),
                );
        }

        // Zoom segments (1× / 2×)
        let zooms = [("zoom-1", "1×", 1.0_f32), ("zoom-2", "2×", 2.0_f32)];
        let mut zoom_track = SegmentTrack::new(format!("{k}:zoom"), "Zoom")
            .role(Role::Group)
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(zooms.iter().position(|z| (self.zoom - z.2).abs() < 0.25));
        for (_, zlabel, _) in zooms {
            zoom_track = zoom_track.segment(Segment::new(zlabel));
        }
        let zoom_strip = zoom_track.build_with(cx, |i, cell| {
            let (zid, zlabel, zval) = zooms[i];
            let mut cell = cell
                .key(format!("{k}:{zid}"))
                .role(Role::Button)
                .label(format!("Zoom {zlabel}"))
                .checked((self.zoom - zval).abs() < 0.25)
                .focusable();
            if let Some(on_zoom) = &self.on_zoom {
                let f = Rc::clone(on_zoom);
                cell = cell.on_press_with(move |s, a| f(s, a, zval));
            }
            cell
        });
        header = header.child(zoom_strip);

        // Time ruler + track lanes
        let gutter_w = 104.0_f32;
        // A narrow window has room for three times along the ruler.
        let ticks = if is_narrow(cx) { 2usize } else { 5 };
        let tick_ms = eff_span / ticks as f64;
        let whole = |ms: f64| ((ms / 100.0).round() as u64).is_multiple_of(10);
        let ticks_in_tenths = !(0..=ticks).all(|i| whole(win_start + i as f64 * tick_ms));
        // What a seek is pulled onto: the ticks of the ruler and the edges of the clips.
        let marks: Rc<[f64]> = (0..=ticks)
            .map(|i| win_start + i as f64 * tick_ms)
            .chain(
                self.tracks
                    .iter()
                    .flat_map(|tr| &tr.blocks)
                    .flat_map(|b| [b.start_ms, b.end_ms]),
            )
            .collect();
        let mut ruler_ticks = row()
            .w(0.0)
            .grow(1.0)
            .h(26.0)
            .align(Align::End)
            .justify(Justify::SpaceBetween)
            .pad_xy(8.0, 3.0);
        for i in 0..=ticks {
            let frac = i as f64 / ticks as f64;
            let ts = win_start + frac * eff_span;
            // A tick between two seconds says its tenth, or its time would be a wrong one.
            let tenths = (ts / 100.0).round() as u64;
            let (secs, tenth) = (tenths / 10, tenths % 10);
            let mut lbl = format!("{:02}:{:02}", secs / 60, secs % 60);
            if ticks_in_tenths {
                lbl.push_str(&format!(".{tenth}"));
            }
            ruler_ticks = ruler_ticks.child(
                col()
                    .align(Align::Center)
                    .gap(2.0)
                    .child(
                        text(lbl)
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_muted),
                    )
                    .child(el().size(1.0, 4.0).fill(c.line_strong)),
            );
        }

        let mut ruler_bar = row()
            .key(format!("{k}:ruler"))
            .role(Role::Slider)
            .label(format!("{} timeline scrubber", self.label))
            .value_text(fmt_timecode(ph))
            .w_full()
            .h(RULER_H)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.small)
            .cursor(Cursor::Pointer)
            .child(
                row()
                    .w(gutter_w)
                    .h_full()
                    .shrink(0.0)
                    .pad_xy(8.0, 0.0)
                    .align(Align::Center)
                    .child(
                        text("TRACKS")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_muted),
                    ),
            )
            .child(Divider::vertical().build(cx))
            .child(ruler_ticks);

        let bound = self.bind.map(|(_, get)| get);
        if let Some(ref on_seek) = self.on_seek {
            let cb_d = Rc::clone(on_seek);
            let cb_k = Rc::clone(on_seek);
            let (drag_marks, key_marks) = (Rc::clone(&marks), Rc::clone(&marks));
            ruler_bar = ruler_bar
                // The handler of the press goes on to the end, as each seek moves the part of the
                // time shown.
                .on_drag_from_press(move |s, a, ev: DragEvent| {
                    let lane_w = (ev.size.w - gutter_w - 1.0).max(1.0);
                    let mut x = ev.at.x;
                    if let Some(get) = bound {
                        let m = get(s);
                        match ev.phase {
                            DragPhase::Start => {
                                *m = ScrubberModel {
                                    dragging: true,
                                    last_x: x,
                                    window: win_start,
                                    ..ScrubberModel::default()
                                };
                            }
                            // The speed is taken across frames: moves that come in one frame
                            // count together with the next.
                            DragPhase::Move if m.clock > m.last_at => {
                                let now = (x - m.last_x) / (m.clock - m.last_at);
                                m.speed = now * 0.7 + m.speed * 0.3;
                                m.last_x = x;
                                m.last_at = m.clock;
                            }
                            DragPhase::Move => {}
                            DragPhase::End => {
                                // Held still before it was let go, the throw has faded.
                                let still = m.clock - m.last_at;
                                let throw = m.speed * THROW * (-still / THROW_FADE).exp();
                                if throw.abs() >= THROW_MIN {
                                    x += throw;
                                }
                                m.dragging = false;
                            }
                        }
                    }
                    let frac = f64::from(((x - gutter_w - 1.0) / lane_w).clamp(0.0, 1.0));
                    let reach = f64::from(SNAP_PX / lane_w) * eff_span;
                    let target = scrub_snap(win_start + frac * eff_span, &drag_marks, reach);
                    cb_d(s, a, target.clamp(0.0, dur));
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let forward = match ev.key.as_str() {
                        "ArrowLeft" => false,
                        "ArrowRight" => true,
                        // As on any slider, Page Up increases.
                        "PageUp" => return seek(&cb_k, s, a, ph + dur * 0.1, dur),
                        "PageDown" => return seek(&cb_k, s, a, ph - dur * 0.1, dur),
                        "Home" => return seek(&cb_k, s, a, 0.0, dur),
                        "End" => return seek(&cb_k, s, a, dur, dur),
                        _ => return false,
                    };
                    let next = if ev.mods.alt {
                        next_mark(ph, &key_marks, forward).unwrap_or(if forward {
                            dur
                        } else {
                            0.0
                        })
                    } else if ev.mods.shift {
                        // To the next tick, not a tick's length from here.
                        let at = (ph - win_start) / tick_ms;
                        let n = if forward {
                            (at + 1e-6).floor() + 1.0
                        } else {
                            (at - 1e-6).ceil() - 1.0
                        };
                        win_start + n * tick_ms
                    } else {
                        ph + if forward { FINE_STEP_MS } else { -FINE_STEP_MS }
                    };
                    seek(&cb_k, s, a, next, dur)
                });
        }
        // While a drag is under way, a clock tells how far apart its moves are.
        if let Some((model, get)) = self.bind
            && model.dragging
        {
            ruler_bar = ruler_bar.on_interval_with(FRAME, move |s, a| get(s).clock += a.elapsed());
        }
        // The time under the pointer: a zone of the ruler for each share of its window.
        if let Some(get) = bound {
            let mut zones = row()
                .key(format!("{k}:hover"))
                .absolute()
                .left(gutter_w + 1.0)
                .right(0.0)
                .top(0.0)
                .bottom(0.0);
            for z in 0..HOVER_ZONES {
                let at = (z as f32 + 0.5) / HOVER_ZONES as f32;
                zones = zones.child(el().grow(1.0).h_full().on_hover(move |s, on| {
                    let m = get(s);
                    if on {
                        m.hover = Some(at);
                    } else if m.hover == Some(at) {
                        m.hover = None;
                    }
                }));
            }
            ruler_bar = ruler_bar.child(zones);
        }
        let ruler_bar = pressable(t, ruler_bar, false);

        // Track rows
        let mut tracks_col = col().w_full().gap(6.0);
        for track in self.tracks {
            let mut lane = el()
                .w(0.0)
                .grow(1.0)
                .h(34.0)
                .fill(c.sunken)
                .border(1.0, c.line)
                .radius(t.radii.small)
                .clip();

            for block in track.blocks {
                // A clip that only touches the window is out of it; one with no length is a mark,
                // which shows on the edge too.
                let out = if block.end_ms > block.start_ms {
                    block.end_ms <= win_start || block.start_ms >= win_end
                } else {
                    block.start_ms < win_start || block.start_ms > win_end
                };
                if out {
                    continue;
                }
                let vis_s = block.start_ms.max(win_start);
                let vis_e = block.end_ms.min(win_end);
                let left_f = ((vis_s - win_start) / eff_span).clamp(0.0, 0.98) as f32;
                let max_w = (1.0 - f64::from(left_f)).max(0.02);
                let width_f = ((vis_e - vis_s) / eff_span).clamp(0.02_f64.min(max_w), max_w) as f32;
                let right_f = (1.0 - left_f - width_f).max(0.0);

                let is_sel = self.selected_block.as_deref() == Some(block.id.as_str());
                let tint = tone_tint(t, block.tone);
                let border_c = if is_sel {
                    c.text_strong
                } else {
                    tone_color(t, block.tone).with_alpha(if t.scheme.is_dark() {
                        0.65
                    } else {
                        0.55
                    })
                };
                let ink = tone_ink(t, block.tone);
                let bid = block.id.clone();

                let mut chip = row()
                    .key(format!("{k}:block-{bid}"))
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(format!("Clip {} on {}", block.label, track.label))
                    .selected(is_sel)
                    .w(0.0)
                    .grow(1.0)
                    .h(26.0)
                    .pad_xy(6.0, 0.0)
                    .gap(5.0)
                    .align(Align::Center)
                    .radius(t.radii.small)
                    .fill(if is_sel {
                        tone_color(t, block.tone).with_alpha(if t.scheme.is_dark() {
                            0.34
                        } else {
                            0.22
                        })
                    } else {
                        tint
                    })
                    .hover_fill(tone_color(t, block.tone).with_alpha(if is_sel {
                        if t.scheme.is_dark() { 0.42 } else { 0.30 }
                    } else if t.scheme.is_dark() {
                        0.26
                    } else {
                        0.16
                    }))
                    .border(if is_sel { 1.5 } else { 1.0 }, border_c)
                    .opacity(if track.muted { 0.52 } else { 1.0 })
                    .animate(quick(t))
                    .clip()
                    .child(
                        el().size(3.0, 14.0)
                            .radius(t.radii.pill)
                            .fill(tone_color(t, block.tone))
                            .shrink(0.0),
                    )
                    .child(
                        text(block.label)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(ink)
                            .max_lines(1),
                    );

                if let Some(ref on_sel) = self.on_select_block {
                    let f = Rc::clone(on_sel);
                    chip = chip.on_press_with(move |s, a| f(s, a, bid.clone()));
                }

                lane = lane.child(
                    row()
                        .absolute()
                        .left(2.0)
                        .right(2.0)
                        .top(3.0)
                        .h(26.0)
                        .align(Align::Center)
                        .child(el().w(0.0).grow(left_f))
                        // A hairline of lane between clips that meet.
                        .child(
                            row()
                                .w(0.0)
                                .grow(width_f)
                                .pad_xy(1.0, 0.0)
                                .child(pressable(t, chip, false)),
                        )
                        .child(el().w(0.0).grow(right_f)),
                );
            }

            let mut tr_head = row()
                .w(gutter_w)
                .h(34.0)
                .shrink(0.0)
                .pad_xy(8.0, 0.0)
                .gap(6.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(c.sunken)
                .border(1.0, c.line);
            if let Some(g) = track.icon {
                tr_head = tr_head.child(
                    icon(g)
                        .size(13.0)
                        .color(if track.muted {
                            c.text_faint
                        } else {
                            c.text_muted
                        })
                        .el()
                        .shrink(0.0),
                );
            }
            tr_head = tr_head.child(
                text(track.label)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(if track.muted {
                        c.text_muted
                    } else {
                        c.text_strong
                    })
                    .max_lines(1),
            );

            tracks_col = tracks_col.child(row().w_full().gap(6.0).child(tr_head).child(lane));
        }

        // Playhead overlay spanning ruler + all tracks cleanly via flex grow proportions
        let mut head_cap = Path::new();
        head_cap.move_to(Point::new(0.0, 0.0));
        head_cap.line_to(Point::new(10.0, 0.0));
        head_cap.line_to(Point::new(10.0, 5.0));
        head_cap.line_to(Point::new(5.0, 10.0));
        head_cap.line_to(Point::new(0.0, 5.0));
        head_cap.close();

        let playhead_overlay = row()
            .absolute()
            .left(gutter_w + 6.0)
            .right(2.0)
            .top(17.0)
            .bottom(0.0)
            .a11y_hidden(true)
            .child(el().key(format!("{k}:ph-pre")).w(0.0).grow(ph_frac))
            .child(
                col()
                    .key(format!("{k}:ph"))
                    .w(10.0)
                    .h_full()
                    .align(Align::Center)
                    .animate(slip_spring())
                    .child(
                        path(head_cap)
                            .view_box(Rect::new(0.0, 0.0, 10.0, 10.0))
                            .size(9.0, 9.0)
                            .path_fill(c.accent),
                    )
                    .child(el().w(1.5).grow(1.0).fill(c.accent)),
            )
            .child(
                el().key(format!("{k}:ph-post"))
                    .w(0.0)
                    .grow((1.0 - ph_frac).max(0.0)),
            );

        // Time runs from left to right, as in a player, in every language.
        let mut timeline_body = col()
            .dir(Direction::Ltr)
            .w_full()
            .gap(6.0)
            .child(ruler_bar)
            .child(tracks_col)
            .child(playhead_overlay);
        // Where a press would land: a faint needle down the tracks and the time, pulled onto a
        // mark as the seek would be. It starts below the ruler: over it, it would take the
        // pointer from the zones that tell where the pointer is.
        if let Some(f) = self.bind.and_then(|(m, _)| m.hover) {
            let reach = eff_span * 1.5 / HOVER_ZONES as f64;
            let at = scrub_snap(win_start + f64::from(f) * eff_span, &marks, reach);
            let frac = ((at - win_start) / eff_span).clamp(0.0, 1.0) as f32;
            let bubble = row()
                .pad_xy(6.0, 2.0)
                .radius(t.radii.small)
                .fill(c.overlay)
                .border(1.0, c.line_strong)
                .child(
                    text(fmt_timecode(at))
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .color(c.text_strong),
                );
            timeline_body = timeline_body.child(
                row()
                    .key(format!("{k}:ghost"))
                    .absolute()
                    .left(gutter_w + 6.0)
                    .right(2.0)
                    .top(RULER_H + 6.0)
                    .bottom(0.0)
                    .a11y_hidden(true)
                    .child(el().w(0.0).grow(frac))
                    .child(
                        col()
                            .w(10.0)
                            .h_full()
                            .align(Align::Center)
                            .child(col().w(0.0).align(Align::Center).child(bubble))
                            .child(el().w(1.0).grow(1.0).fill(c.text_muted.with_alpha(0.45))),
                    )
                    .child(el().w(0.0).grow((1.0 - frac).max(0.0)))
                    .enter(Transition::fade(quick(t))),
            );
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .w_full()
                .pad(t.spacing.s3)
                .gap(10.0)
                .child(header)
                .child(timeline_body),
        )
    }
}

// ---------------------------------------------------------------------------
// 2. PhotoViewer + PhotoViewerItem
// ---------------------------------------------------------------------------

/// One media frame displayed inside a [`PhotoViewer`] strip and modal lightbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhotoViewerItem {
    /// Stable identifier for this photo item.
    pub id: String,
    /// Photo headline shown in the lightbox and preview footer.
    pub title: String,
    /// Optional descriptive caption.
    pub caption: Option<String>,
    /// Optional dimensions / technical metadata string (e.g. `"3840 × 2160 · RAW"`).
    pub meta: Option<String>,
    /// Semantic tone styling the vector artwork frame.
    pub tone: Tone,
    /// Optional vector icon centered on the vector artwork frame.
    pub icon: Option<Builtin>,
}

impl PhotoViewerItem {
    /// Creates a photo item with `id` and `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> PhotoViewerItem {
        PhotoViewerItem {
            id: id.into(),
            title: title.into(),
            caption: None,
            meta: None,
            tone: Tone::Accent,
            icon: Some(Builtin::Camera),
        }
    }

    /// Sets the descriptive caption below the title.
    pub fn caption(mut self, text: impl Into<String>) -> Self {
        self.caption = Some(text.into());
        self
    }

    /// Sets technical metadata (resolution, lens, format).
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// Sets the semantic accent tone of the preview frame.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the icon glyph shown inside the preview artwork.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// The words a [`PhotoViewer`] says, which the app gives (the kit has none of its own). Each
/// left empty is not said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhotoViewerLabels {
    /// What the card says with no photos ("No photos").
    pub empty: String,
    /// The button that opens the lightbox ("Open").
    pub open: String,
    /// The lightbox's name with no photo in it ("Photo viewer").
    pub viewer: String,
    /// The zoom buttons ("Zoom out", "Reset zoom", "Zoom in").
    pub zoom_out: String,
    /// See `zoom_out`.
    pub zoom_reset: String,
    /// See `zoom_out`.
    pub zoom_in: String,
    /// The button that closes the lightbox ("Close").
    pub close: String,
    /// The arrows ("Previous photo", "Next photo").
    pub previous: String,
    /// See `previous`.
    pub next: String,
    /// What the lightbox says under a photo with no caption ("← → to browse, Esc to close").
    pub hint: String,
}

/// A thumbnail gets no narrower than this: with more photos than fit, the strip scrolls.
const THUMB_MIN_W: f32 = 72.0;

/// Fullscreen modal lightbox gallery (`build_overlay`) paired with a clean inline preview card
/// and selectable filmstrip trigger (`build`).
///
/// Supports `Escape` / Close button dismiss, keyboard `ArrowLeft`/`ArrowRight` navigation,
/// zoom `-` / `100%` / `+` controls, live counter (`"2 / 4"`), caption/metadata bar, and
/// clickable bottom thumbnail filmstrip.
pub struct PhotoViewer<S> {
    key: Key,
    labels: PhotoViewerLabels,
    items: Vec<PhotoViewerItem>,
    current: usize,
    zoom: f32,
    on_open: Option<Handler<S, usize>>,
    on_select: Option<Handler<S, usize>>,
    on_zoom: Option<Handler<S, f32>>,
    on_close: Option<Action<S>>,
}

impl<S: 'static> PhotoViewer<S> {
    /// Creates a photo viewer saying `labels`, for `items` positioned at `current`.
    pub fn new(
        key: impl Into<Key>,
        labels: PhotoViewerLabels,
        items: impl IntoIterator<Item = PhotoViewerItem>,
        current: usize,
    ) -> PhotoViewer<S> {
        let list: Vec<PhotoViewerItem> = items.into_iter().collect();
        let idx = if list.is_empty() {
            0
        } else {
            current.min(list.len() - 1)
        };
        PhotoViewer {
            key: key.into(),
            labels,
            items: list,
            current: idx,
            zoom: 1.0,
            on_open: None,
            on_select: None,
            on_zoom: None,
            on_close: None,
        }
    }

    /// Sets the active zoom scale (`0.5..=2.5`, default `1.0`).
    pub fn zoom(mut self, scale: f32) -> Self {
        self.zoom = finite_f32(scale, 1.0).clamp(0.5, 2.5);
        self
    }

    /// Called with the clicked index when the user triggers the fullscreen lightbox from the
    /// inline gallery preview.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Called with the newly selected photo index on prev/next/thumbnail/arrow navigation.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with the updated zoom factor (`0.5..=2.5`) on zoom button presses.
    pub fn on_zoom(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_zoom = Some(Rc::new(f));
        self
    }

    /// Called when the user dismisses the modal lightbox (Close button, backdrop, or Escape).
    pub fn on_close(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Builds the inline gallery preview card and clickable thumbnail filmstrip trigger.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        if self.items.is_empty() {
            return card_frame(
                t,
                CardStyle::Raised,
                col().key(self.key).w_full().pad(t.spacing.s4).child(
                    text(self.labels.empty)
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
            );
        }

        let total = self.items.len();
        let cur = self.current.min(total - 1);
        let active = &self.items[cur];

        let mut open_btn = Button::new(format!("{k}:open"), self.labels.open.clone())
            .size(ButtonSize::Compact)
            .icon(Builtin::Expand);
        if let Some(on_open) = &self.on_open {
            let f = Rc::clone(on_open);
            let thumb = format!("{k}:thumb-{cur}");
            open_btn = open_btn.on_press(move |s, a| {
                a.scroll_into_view(thumb.clone());
                f(s, a, cur);
            });
        }
        let open_btn = open_btn.build(cx);

        let mut strip = row()
            .key(format!("{k}:strip"))
            .w_full()
            .gap(8.0)
            .scroll_x()
            .hide_bar_x();
        for (i, item) in self.items.iter().enumerate() {
            let is_cur = i == cur;
            let mut thumb = Card::new()
                .key(format!("{k}:strip-{i}"))
                .style(CardStyle::Sunken)
                .pad(4.0)
                .selected(is_cur)
                .child(
                    el().w_full()
                        .h(52.0)
                        .radius(t.radii.small)
                        .clip()
                        .child(vector_art_banner(cx, 160.0, 52.0, item.tone, i, item.icon)),
                )
                .child(
                    text(item.title.clone())
                        .font_size(t.text.xs.size)
                        .weight(if is_cur {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if is_cur { c.text_strong } else { c.text_muted })
                        .max_lines(1),
                );
            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                thumb = thumb.on_press(item.title.clone(), move |s, a| f(s, a, i));
            }
            strip = strip.child(thumb.build(cx).w(0.0).grow(1.0).min_w(THUMB_MIN_W).gap(4.0));
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .w_full()
                .pad(t.spacing.s3)
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(8.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(
                                    text(active.title.clone())
                                        .font_size(t.text.sm.size)
                                        .weight(t.text.weight.semibold)
                                        .color(c.text_strong)
                                        .max_lines(1),
                                )
                                .child(
                                    text(
                                        active
                                            .meta
                                            .clone()
                                            .unwrap_or_else(|| format!("{} / {}", cur + 1, total)),
                                    )
                                    .font_size(t.text.xs.size)
                                    .family(Family::Mono)
                                    .color(c.text_muted)
                                    .max_lines(1),
                                ),
                        )
                        .child(
                            Tag::new(format!("{} / {total}", cur + 1))
                                .tone(Tone::Neutral)
                                .size(TagSize::Small)
                                .build(cx),
                        )
                        .child(open_btn),
                )
                .child(
                    el().w_full()
                        .h(108.0)
                        .radius(t.radii.medium)
                        .border(1.0, c.line)
                        .clip()
                        .child(vector_art_banner(
                            cx,
                            800.0,
                            108.0,
                            active.tone,
                            cur,
                            active.icon,
                        )),
                )
                .child(strip),
        )
    }

    /// Builds the fullscreen modal lightbox `[scrim, dialog_panel]` overlays to append to the
    /// root view when open.
    pub fn build_overlay(mut self, cx: &Cx) -> [El<S>; 2] {
        let t = cx.theme();
        let c = &t.colors;
        let (vw, vh) = cx.size();
        let k = self.key.as_str().to_owned();
        // However a photo is chosen, its thumbnail comes into view.
        if let Some(on_select) = self.on_select.take() {
            let k = k.clone();
            self.on_select = Some(Rc::new(move |s, a, i| {
                a.scroll_into_view(format!("{k}:thumb-{i}"));
                on_select(s, a, i);
            }));
        }
        let total = self.items.len();
        let cur = if total == 0 {
            0
        } else {
            self.current.min(total - 1)
        };
        let zoom = self.zoom;

        let dim = overlay()
            .key(format!("{k}:scrim"))
            .passive()
            .placement(Placement::default().margin(0.0))
            .size(vw, vh)
            .fill(scrim_for(cx))
            .enter(Transition::fade(Motion::ease(t.motion.normal)))
            .exit(Transition::fade(Motion::ease(t.motion.fast)));

        let active = self.items.get(cur);
        let title_str = active
            .map(|a| a.title.clone())
            .unwrap_or_else(|| self.labels.viewer.clone());
        let caption_str = active.and_then(|a| a.caption.clone());
        let meta_str = active.and_then(|a| a.meta.clone());
        let counter = if total == 0 {
            "0 / 0".to_string()
        } else {
            format!("{} / {total}", cur + 1)
        };

        // Top lightbox toolbar: counter, zoom controls, close button
        let mk_zoom_btn = |zid: &str, lbl: &str, txt: &str, target: f32| -> El<S> {
            let mut b = Button::new(format!("{k}:{zid}"), txt)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::XSmall);
            if let Some(on_z) = &self.on_zoom {
                let f = Rc::clone(on_z);
                b = b.on_press(move |s, a| f(s, a, target.clamp(0.5, 2.5)));
            }
            b.build(cx).label(lbl)
        };

        let mut top_bar = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(
                Tag::new(counter.clone())
                    .tone(Tone::Accent)
                    .size(TagSize::Small)
                    .build(cx),
            )
            .child(
                text(title_str.clone())
                    .grow(1.0)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .max_lines(1),
            )
            .child(mk_zoom_btn(
                "zoom-out",
                &self.labels.zoom_out,
                "−",
                (zoom - 0.25).max(0.5),
            ))
            .child(mk_zoom_btn(
                "zoom-reset",
                &self.labels.zoom_reset,
                &format!("{:.0}%", zoom * 100.0),
                1.0,
            ))
            .child(mk_zoom_btn(
                "zoom-in",
                &self.labels.zoom_in,
                "+",
                (zoom + 0.25).min(2.5),
            ));

        if let Some(ref on_close) = self.on_close {
            let on_close = Rc::clone(on_close);
            top_bar = top_bar.child(
                IconButton::new(
                    format!("{k}:close"),
                    self.labels.close.clone(),
                    Builtin::Close,
                )
                .size(ButtonSize::XSmall)
                .on_press(move |s, a| on_close(s, a))
                .build(cx),
            );
        }

        // Main stage with prev/next buttons and zoomed preview canvas
        let stage_h = 310.0_f32;
        let art_w = (540.0 * zoom).clamp(260.0, 960.0);
        let art_h = (250.0 * zoom).clamp(140.0, 440.0);

        let nav_btn = |slug: &str, lbl: &str, glyph: Builtin, to: usize| -> El<S> {
            let mut b = IconButton::new(format!("{k}:{slug}"), lbl, glyph)
                .variant(ButtonVariant::Outline)
                .disabled(total <= 1);
            if total > 1
                && let Some(on_sel) = &self.on_select
            {
                let f = Rc::clone(on_sel);
                b = b.on_press(move |s, a| f(s, a, to));
            }
            b.build(cx)
        };
        let prev_btn = nav_btn(
            "prev",
            &self.labels.previous,
            Builtin::ChevronLeft,
            (cur + total.max(1) - 1) % total.max(1),
        );
        let next_btn = nav_btn(
            "next",
            &self.labels.next,
            Builtin::ChevronRight,
            (cur + 1) % total.max(1),
        );

        let canvas_view = card_frame(
            t,
            CardStyle::Sunken,
            el().w(0.0).grow(1.0).h(stage_h).clip().center().child(
                el().size(art_w, art_h)
                    .radius(t.radii.medium)
                    .border(1.0, c.line_strong)
                    .clip()
                    .child(vector_art_banner(
                        cx,
                        art_w,
                        art_h,
                        active.map_or(Tone::Accent, |a| a.tone),
                        cur,
                        active.and_then(|a| a.icon),
                    )),
            ),
        );

        let stage_row = row()
            .w_full()
            .align(Align::Center)
            .gap(10.0)
            .child(prev_btn)
            .child(canvas_view)
            .child(next_btn);

        // Caption & metadata bar
        let mut meta_bar = row().w_full().align(Align::Center).gap(10.0);
        meta_bar = meta_bar.child(
            text(caption_str.unwrap_or_else(|| self.labels.hint.clone()))
                .grow(1.0)
                .font_size(t.text.sm.size)
                .color(c.text_body)
                .max_lines(2),
        );
        if let Some(meta) = meta_str {
            meta_bar = meta_bar.child(
                text(meta)
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .color(c.text_muted)
                    .shrink(0.0),
            );
        }

        // Bottom selectable thumbnail filmstrip
        let mut filmstrip = row()
            .key(format!("{k}:thumbs"))
            .w_full()
            .gap(8.0)
            .scroll_x()
            .hide_bar_x();
        for (i, item) in self.items.iter().enumerate() {
            let is_cur = i == cur;
            let mut thumb = Card::new()
                .key(format!("{k}:thumb-{i}"))
                .style(CardStyle::Sunken)
                .pad(4.0)
                .selected(is_cur)
                .child(
                    el().w_full()
                        .h(40.0)
                        .radius(t.radii.small)
                        .clip()
                        .child(vector_art_banner(cx, 120.0, 40.0, item.tone, i, item.icon)),
                )
                .child(
                    text(item.title.clone())
                        .font_size(t.text.xs.size)
                        .color(if is_cur { c.text_strong } else { c.text_muted })
                        .max_lines(1),
                );
            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                thumb = thumb.on_press(item.title.clone(), move |s, a| f(s, a, i));
            }
            filmstrip = filmstrip.child(
                thumb
                    .build(cx)
                    .w(0.0)
                    .grow(1.0)
                    .min_w(THUMB_MIN_W)
                    .gap(3.0)
                    .radius(t.radii.small),
            );
        }

        let panel_w = (vw - 64.0).clamp(360.0, 780.0);
        let mut panel = overlay()
            .key(format!("{k}:lightbox"))
            .role(Role::Dialog)
            .label(format!("{title_str} ({counter})"))
            .modal()
            .w(panel_w)
            .pad(t.spacing.s4)
            .fill(c.raised)
            .border(
                1.0,
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            )
            .radius(t.radii.large)
            .enter(dialog_enter(t))
            .exit(dialog_exit(t))
            .initial_focus(format!("{k}:close"))
            .child(
                col()
                    .w_full()
                    .gap(12.0)
                    .child(top_bar)
                    .child(stage_row)
                    .child(meta_bar)
                    .child(filmstrip),
            );

        if let Some(on_close) = self.on_close {
            panel = panel.on_dismiss_with(move |s, a| on_close(s, a));
        }
        if total > 1
            && let Some(on_sel) = self.on_select
        {
            panel = panel.on_key_with(move |s, a, ev: &KeyEvent| match ev.key.as_str() {
                "ArrowLeft" => {
                    on_sel(s, a, (cur + total - 1) % total);
                    true
                }
                "ArrowRight" => {
                    on_sel(s, a, (cur + 1) % total);
                    true
                }
                _ => false,
            });
        }

        [dim, panel]
    }
}

// ---------------------------------------------------------------------------
// 3. PeerCursor + PeerCursorStage + PeerCursorData
// ---------------------------------------------------------------------------

/// Live position and identity of one collaborator cursor on a [`PeerCursorStage`].
#[derive(Clone, Debug, PartialEq)]
pub struct PeerCursorData {
    /// Stable collaborator identifier.
    pub id: String,
    /// Collaborator display name shown in the cursor badge.
    pub name: String,
    /// Normalized horizontal position in `0.0..=1.0`.
    pub x: f32,
    /// Normalized vertical position in `0.0..=1.0`.
    pub y: f32,
    /// Semantic color tone identifying this collaborator.
    pub tone: Tone,
    /// Optional status/action text (e.g. `"Editing hero"`).
    pub status: Option<String>,
    /// Whether this collaborator cursor is currently visible on the stage.
    pub active: bool,
}

impl PeerCursorData {
    /// Creates a collaborator cursor with finite-guarded normalized coordinates `x, y` in `0.0..=1.0`.
    pub fn new(id: impl Into<String>, name: impl Into<String>, x: f32, y: f32) -> PeerCursorData {
        PeerCursorData {
            id: id.into(),
            name: name.into(),
            x: finite_f32(x, 0.5).clamp(0.0, 1.0),
            y: finite_f32(y, 0.5).clamp(0.0, 1.0),
            tone: Tone::Accent,
            status: None,
            active: true,
        }
    }

    /// Sets the semantic color tone for this collaborator's pointer and pill.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets an optional live action label (e.g. `"Editing hero"`).
    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = Some(status.into());
        self
    }

    /// Sets whether the cursor is visible on the stage.
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }
}

/// One multiplayer collaborator pointer arrow (`weft::Path`) with high-contrast name & status pill.
pub struct PeerCursor<S> {
    key: Key,
    data: PeerCursorData,
    selected: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> PeerCursor<S> {
    /// Creates a collaborator cursor element from `data`.
    pub fn new(key: impl Into<Key>, data: PeerCursorData) -> PeerCursor<S> {
        PeerCursor {
            key: key.into(),
            data,
            selected: false,
            on_press: None,
        }
    }

    /// Highlights the cursor pill as selected.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    /// Called when the user activates this collaborator cursor.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the collaborator cursor element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let tone = self.data.tone;
        let accent = tone_color(t, tone);

        // Crisp vector pointer arrow polygon
        let mut arrow = Path::new();
        arrow.move_to(Point::new(1.5, 1.5));
        arrow.line_to(Point::new(1.5, 15.5));
        arrow.line_to(Point::new(5.6, 11.8));
        arrow.line_to(Point::new(9.2, 16.5));
        arrow.line_to(Point::new(11.4, 15.2));
        arrow.line_to(Point::new(7.9, 10.6));
        arrow.line_to(Point::new(13.5, 10.4));
        arrow.close();

        let pointer = path(arrow)
            .view_box(Rect::new(0.0, 0.0, 16.0, 18.0))
            .size(15.0, 17.0)
            .path_fill(accent)
            .path_stroke(c.raised, 1.25)
            .stroke_join(Join::Round)
            .shrink(0.0)
            .a11y_hidden(true);

        let mut pill = Tag::new(self.data.name.clone()).tone(tone);
        if let Some(status) = self.data.status {
            pill = pill.detail(status);
        }
        let pill = pill.build(cx);

        let mut wrap = row()
            .key(self.key)
            .role(Role::Button)
            .press(t, Press::Standard)
            .label(format!("Collaborator {}", self.data.name))
            .selected(self.selected)
            .align(Align::Start)
            .gap(2.0)
            .child(pointer)
            .child(el().pad_xy(0.0, 6.0).child(pill));

        if let Some(cb) = self.on_press {
            wrap = wrap.on_press_with(move |s, a| cb(s, a));
        }

        pressable(t, wrap, false)
    }
}

/// Shared multiplayer presence stage positioning multiple [`PeerCursor`] pointers over a
/// collaborative workspace with interactive presence toggle chips and peer selection.
pub struct PeerCursorStage<S> {
    key: Key,
    label: String,
    peers: Vec<PeerCursorData>,
    selected: Option<String>,
    height: f32,
    on_select: Option<Handler<S, String>>,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> PeerCursorStage<S> {
    /// Creates a shared collaborator cursor stage for `peers`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        peers: impl IntoIterator<Item = PeerCursorData>,
    ) -> PeerCursorStage<S> {
        PeerCursorStage {
            key: key.into(),
            label: label.into(),
            peers: peers.into_iter().collect(),
            selected: None,
            height: 204.0,
            on_select: None,
            on_toggle: None,
        }
    }

    /// Highlights the peer matching `peer_id`.
    pub fn selected(mut self, peer_id: Option<String>) -> Self {
        self.selected = peer_id;
        self
    }

    /// Sets the canvas stage height in logical px (default `204.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = finite_f32(px, 204.0).clamp(140.0, 480.0);
        self
    }

    /// Called with `peer.id` when the user clicks a collaborator cursor on the stage.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with `peer.id` when the user toggles a collaborator's presence chip.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the multiplayer cursor stage element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let stage_h = self.height;

        let active_count = self.peers.iter().filter(|p| p.active).count();

        // Top presence toggle bar
        let mut presence_bar = row().w_full().align(Align::Center).gap(6.0).child(
            text(self.label)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        presence_bar = presence_bar.child(
            Tag::new(format!("{active_count} live"))
                .tone(Tone::Success)
                .size(TagSize::Small)
                .build(cx),
        );
        presence_bar = presence_bar.child(el().grow(1.0));

        for peer in &self.peers {
            // A toggle in the peer's own tone while live, so `selected` (which lights a tag in
            // the accent) is not used; tools hear the state from `checked`.
            let mut chip = Tag::new(peer.name.clone())
                .key(format!("{k}:peer-{}", peer.id))
                .tone(if peer.active {
                    peer.tone
                } else {
                    Tone::Neutral
                })
                .size(TagSize::Medium);
            if let Some(on_toggle) = &self.on_toggle {
                let f = Rc::clone(on_toggle);
                let pid = peer.id.clone();
                chip = chip.on_press(move |s, a| f(s, a, pid.clone()));
            }
            presence_bar = presence_bar.child(
                chip.build(cx)
                    .label(format!("Toggle {} presence", peer.name))
                    .checked(peer.active),
            );
        }

        // Grounded mock workspace canvas beneath peer cursors
        let mock_doc = col()
            .w_full()
            .h_full()
            .pad(14.0)
            .gap(10.0)
            .a11y_hidden(true)
            .child(
                row()
                    .w_full()
                    .gap(10.0)
                    .child(
                        col()
                            .w(0.0)
                            .grow(1.4)
                            .h(68.0)
                            .pad(10.0)
                            .gap(6.0)
                            .fill(c.raised)
                            .border(1.0, c.line)
                            .radius(t.radii.small)
                            .child(el().w(96.0).h(8.0).radius(t.radii.pill).fill(c.line_strong))
                            .child(el().w_full().h(6.0).radius(t.radii.pill).fill(c.line))
                            .child(el().w(120.0).h(6.0).radius(t.radii.pill).fill(c.line)),
                    )
                    .child(
                        col()
                            .w(0.0)
                            .grow(1.0)
                            .h(68.0)
                            .pad(10.0)
                            .gap(6.0)
                            .fill(c.raised)
                            .border(1.0, c.line)
                            .radius(t.radii.small)
                            .child(el().w(68.0).h(8.0).radius(t.radii.pill).fill(c.line_strong))
                            .child(el().w_full().h(20.0).radius(t.radii.pill).fill(c.sunken)),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .gap(10.0)
                    .child(
                        el().w(0.0)
                            .grow(1.0)
                            .h_full()
                            .fill(c.raised)
                            .border(1.0, c.line)
                            .radius(t.radii.small),
                    )
                    .child(
                        el().w(0.0)
                            .grow(1.0)
                            .h_full()
                            .fill(c.raised)
                            .border(1.0, c.line)
                            .radius(t.radii.small),
                    ),
            );

        let mut canvas = card_frame(
            t,
            CardStyle::Sunken,
            el().w_full().h(stage_h).clip().child(mock_doc),
        );

        for peer in self.peers.into_iter().filter(|p| p.active) {
            let pid = peer.id.clone();
            let is_sel = self.selected.as_deref() == Some(pid.as_str());
            let x_f = finite_f32(peer.x, 0.5).clamp(0.04, 0.72);
            let y_px = finite_f32(peer.y, 0.5).clamp(0.06, 0.76) * (stage_h - 44.0).max(20.0);

            let mut cursor_builder =
                PeerCursor::new(format!("{k}:cursor-{pid}"), peer).selected(is_sel);
            if let Some(ref on_sel) = self.on_select {
                let f = Rc::clone(on_sel);
                cursor_builder = cursor_builder.on_press(move |s, a| f(s, a, pid.clone()));
            }
            let cursor_el = cursor_builder.build(cx);

            canvas = canvas.child(
                row()
                    .absolute()
                    .left(8.0)
                    .right(8.0)
                    .top(y_px)
                    .align(Align::Start)
                    .child(el().w(0.0).grow(x_f))
                    .child(cursor_el)
                    .child(el().w(0.0).grow((1.0 - x_f).max(0.0))),
            );
        }

        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .w_full()
                .pad(t.spacing.s3)
                .gap(10.0)
                .child(presence_bar)
                .child(canvas),
        )
    }
}

// ---------------------------------------------------------------------------
// 5. MediaLibrary + MediaAsset + MediaKind + MediaViewMode + filter_media_assets
// ---------------------------------------------------------------------------

/// Category of an asset managed inside a [`MediaLibrary`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaKind {
    /// Still raster or vector image.
    Image,
    /// Video clip or motion render.
    Video,
    /// Audio track or sound effect.
    Audio,
    /// Document, PDF, or specification file.
    Document,
}

impl MediaKind {
    /// All supported media categories in filter-bar order.
    pub const ALL: [MediaKind; 4] = [
        MediaKind::Image,
        MediaKind::Video,
        MediaKind::Audio,
        MediaKind::Document,
    ];

    /// Short filter label shown on category pills.
    pub fn label(self) -> &'static str {
        match self {
            MediaKind::Image => "Images",
            MediaKind::Video => "Video",
            MediaKind::Audio => "Audio",
            MediaKind::Document => "Docs",
        }
    }

    /// Stable key slug for script & assistive identification.
    pub fn id(self) -> &'static str {
        match self {
            MediaKind::Image => "image",
            MediaKind::Video => "video",
            MediaKind::Audio => "audio",
            MediaKind::Document => "document",
        }
    }

    /// Vector icon representing this media category.
    pub fn icon(self) -> Builtin {
        match self {
            MediaKind::Image => Builtin::Camera,
            MediaKind::Video => Builtin::Play,
            MediaKind::Audio => Builtin::Music,
            MediaKind::Document => Builtin::File,
        }
    }

    /// Default semantic accent tone for this media category.
    pub fn tone(self) -> Tone {
        match self {
            MediaKind::Image => Tone::Accent,
            MediaKind::Video => Tone::Warning,
            MediaKind::Audio => Tone::Success,
            MediaKind::Document => Tone::Neutral,
        }
    }
}

/// Layout mode of a [`MediaLibrary`] asset list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaViewMode {
    /// Three-column thumbnail card grid.
    #[default]
    Grid,
    /// Compact horizontal metadata table rows.
    List,
}

/// One selectable media asset item displayed in a [`MediaLibrary`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaAsset {
    /// Stable unique asset identifier.
    pub id: String,
    /// Filename or display title.
    pub name: String,
    /// Media category (image, video, audio, document).
    pub kind: MediaKind,
    /// Human-readable file size (e.g. `"2.4 MB"`).
    pub size: String,
    /// Optional dimensions, duration, or page count (e.g. `"2400 × 1600"`, `"01:18"`).
    pub dimensions: Option<String>,
    /// Optional semantic tone override for the thumbnail preview.
    pub tone: Option<Tone>,
}

impl MediaAsset {
    /// Creates a media asset entry.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: MediaKind,
        size: impl Into<String>,
    ) -> MediaAsset {
        MediaAsset {
            id: id.into(),
            name: name.into(),
            kind,
            size: size.into(),
            dimensions: None,
            tone: None,
        }
    }

    /// Sets dimensions, duration, or page-count metadata.
    pub fn dimensions(mut self, dims: impl Into<String>) -> Self {
        self.dimensions = Some(dims.into());
        self
    }

    /// Overrides the category's default accent tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// Filters `assets` by optional [`MediaKind`] and case-insensitive search `query`, returning
/// the indices of matching items in original order.
pub fn filter_media_assets(
    assets: &[MediaAsset],
    kind: Option<MediaKind>,
    query: &str,
) -> Vec<usize> {
    let q = query.trim();
    assets
        .iter()
        .enumerate()
        .filter_map(|(i, asset)| {
            if let Some(k) = kind
                && asset.kind != k
            {
                return None;
            }
            if q.is_empty() {
                return Some(i);
            }
            let name_hit = fuzzy_match(q, &asset.name, false).is_some();
            let dim_hit = asset
                .dimensions
                .as_deref()
                .is_some_and(|d| fuzzy_match(q, d, false).is_some());
            let kind_hit = fuzzy_match(q, asset.kind.label(), false).is_some();
            let size_hit = fuzzy_match(q, &asset.size, false).is_some();
            if name_hit || dim_hit || kind_hit || size_hit {
                Some(i)
            } else {
                None
            }
        })
        .collect()
}

/// Turnkey desktop asset browser panel composing canonical [`SearchBar`] and [`ProgressBar`],
/// with kind filter pills, Grid/List view toggle, multi-select cards/rows, upload progress row,
/// and selection footer.
pub struct MediaLibrary<S> {
    key: Key,
    label: String,
    assets: Vec<MediaAsset>,
    query: String,
    kind_filter: Option<MediaKind>,
    view_mode: MediaViewMode,
    selected: BTreeSet<String>,
    uploading: Option<(String, f64)>,
    on_query: Option<Handler<S, String>>,
    on_kind: Option<Handler<S, Option<MediaKind>>>,
    on_view_mode: Option<Handler<S, MediaViewMode>>,
    on_toggle_select: Option<Handler<S, String>>,
    on_clear_selection: Option<Action<S>>,
}

impl<S: 'static> MediaLibrary<S> {
    /// Creates a desktop media library browser for `assets`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        assets: impl IntoIterator<Item = MediaAsset>,
    ) -> MediaLibrary<S> {
        MediaLibrary {
            key: key.into(),
            label: label.into(),
            assets: assets.into_iter().collect(),
            query: String::new(),
            kind_filter: None,
            view_mode: MediaViewMode::Grid,
            selected: BTreeSet::new(),
            uploading: None,
            on_query: None,
            on_kind: None,
            on_view_mode: None,
            on_toggle_select: None,
            on_clear_selection: None,
        }
    }

    /// Sets the current search query string.
    pub fn query(mut self, q: impl Into<String>) -> Self {
        self.query = q.into();
        self
    }

    /// Sets the active [`MediaKind`] filter (`None` shows all categories).
    pub fn kind_filter(mut self, kind: Option<MediaKind>) -> Self {
        self.kind_filter = kind;
        self
    }

    /// Sets the active layout mode (`Grid` or `List`).
    pub fn view_mode(mut self, mode: MediaViewMode) -> Self {
        self.view_mode = mode;
        self
    }

    /// Sets the currently selected asset IDs.
    pub fn selected(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.selected = ids.into_iter().map(Into::into).collect();
        self
    }

    /// Displays an active upload progress row composing canonical [`ProgressBar`] (`0.0..=1.0`).
    pub fn uploading(mut self, filename: impl Into<String>, progress: f64) -> Self {
        let p = finite_f64(progress, 0.0).clamp(0.0, 1.0);
        self.uploading = Some((filename.into(), p));
        self
    }

    /// Called when the search query changes.
    pub fn on_query(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_query = Some(Rc::new(f));
        self
    }

    /// Called when a media kind filter pill is activated.
    pub fn on_kind(mut self, f: impl Fn(&mut S, &mut Act, Option<MediaKind>) + 'static) -> Self {
        self.on_kind = Some(Rc::new(f));
        self
    }

    /// Called when the user switches between Grid and List view.
    pub fn on_view_mode(mut self, f: impl Fn(&mut S, &mut Act, MediaViewMode) + 'static) -> Self {
        self.on_view_mode = Some(Rc::new(f));
        self
    }

    /// Called with `asset.id` when the user toggles selection on an asset card or row.
    pub fn on_toggle_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_select = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks "Clear" in the selection footer.
    pub fn on_clear_selection(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_clear_selection = Some(Rc::new(f));
        self
    }

    /// Builds the desktop media library panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let filtered_indices = filter_media_assets(&self.assets, self.kind_filter, &self.query);

        // Top search bar + Grid/List view toggle
        let mut search = SearchBar::new(format!("{k}:search"), &self.label, &self.query)
            .placeholder("Filter assets by name or size…");
        if let Some(ref on_q) = self.on_query {
            let f = Rc::clone(on_q);
            let f_clr = Rc::clone(on_q);
            search = search
                .on_change(move |s, a, q| f(s, a, q))
                .on_clear(move |s, a| f_clr(s, a, String::new()));
        }

        let mk_view_btn = |vid: &str, vlabel: &str, glyph: Builtin, mode: MediaViewMode| -> El<S> {
            let mut b = IconButton::new(format!("{k}:{vid}"), vlabel, glyph)
                .size(ButtonSize::Small)
                .selected(self.view_mode == mode);
            if let Some(on_vm) = &self.on_view_mode {
                let f = Rc::clone(on_vm);
                b = b.on_press(move |s, a| f(s, a, mode));
            }
            b.build(cx)
        };

        let view_toggle = row()
            .gap(2.0)
            .shrink(0.0)
            .child(mk_view_btn(
                "view-grid",
                "Grid view",
                Builtin::Blocks,
                MediaViewMode::Grid,
            ))
            .child(mk_view_btn(
                "view-list",
                "List view",
                Builtin::ListChecks,
                MediaViewMode::List,
            ));

        let top_bar = row()
            .w_full()
            .align(Align::Center)
            .gap(8.0)
            .child(el().w(0.0).grow(1.0).child(search.build(cx)))
            .child(view_toggle);

        // Kind filter pills strip
        let mut filter_row = row_or_wrap(is_narrow(cx))
            .w_full()
            .align(Align::Center)
            .gap(6.0);
        let mk_kind_pill = |kid: &str, label: String, target: Option<MediaKind>| -> El<S> {
            let mut pill = Tag::new(label.clone())
                .key(format!("{k}:{kid}"))
                .size(TagSize::Large)
                .selected(self.kind_filter == target);
            if let Some(on_k) = &self.on_kind {
                let f = Rc::clone(on_k);
                pill = pill.on_press(move |s, a| f(s, a, target));
            }
            pill.build(cx).label(format!("Filter {label}"))
        };

        filter_row = filter_row.child(mk_kind_pill(
            "kind-all",
            format!("All ({})", self.assets.len()),
            None,
        ));
        for kind in MediaKind::ALL {
            let cnt = self.assets.iter().filter(|a| a.kind == kind).count();
            filter_row = filter_row.child(mk_kind_pill(
                &format!("kind-{}", kind.id()),
                format!("{} ({cnt})", kind.label()),
                Some(kind),
            ));
        }

        // Optional active upload progress row composing canonical ProgressBar
        let upload_row = self.uploading.map(|(fname, prog)| {
            let pct = whole_percent(prog * 100.0);
            col()
                .key(format!("{k}:upload"))
                .w_full()
                .pad_xy(10.0, 8.0)
                .gap(6.0)
                .radius(t.radii.medium)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(6.0)
                        .child(
                            icon(Builtin::Folder)
                                .size(13.0)
                                .color(c.accent)
                                .el()
                                .shrink(0.0),
                        )
                        .child(
                            text(format!("Uploading {fname}"))
                                .grow(1.0)
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong)
                                .max_lines(1),
                        )
                        .child(
                            text(format!("{pct:.0}%"))
                                .font_size(t.text.xs.size)
                                .family(Family::Mono)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .shrink(0.0),
                        ),
                )
                .child(
                    ProgressBar::new(
                        format!("{k}:upload-bar"),
                        format!("Upload progress for {fname}"),
                    )
                    .value(Some(prog))
                    .value_text(format!("{pct:.0}%"))
                    .tone(Tone::Accent)
                    .build(cx),
                )
        });

        // Asset Grid or List body
        let body: El<S> = if filtered_indices.is_empty() {
            card_frame(
                t,
                CardStyle::Sunken,
                col()
                    .w_full()
                    .pad_xy(16.0, 28.0)
                    .align(Align::Center)
                    .gap(4.0)
                    .child(icon(Builtin::Search).size(18.0).color(c.text_muted).el())
                    .child(
                        text("No matching assets")
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(
                        text("Try clearing the search query or switching category.")
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
        } else {
            match self.view_mode {
                MediaViewMode::Grid => {
                    let narrow = is_narrow(cx);
                    let cols = if narrow { 2usize } else { 3 };
                    let mut grid = col().w_full().gap(10.0);
                    for chunk in filtered_indices.chunks(cols) {
                        let mut grid_row = row().w_full().gap(10.0);
                        for &idx in chunk {
                            let asset = &self.assets[idx];
                            let aid = asset.id.clone();
                            let is_sel = self.selected.contains(&aid);
                            let tone = asset.tone.unwrap_or_else(|| asset.kind.tone());

                            let mut card = Card::new()
                                .key(format!("{k}:asset-{aid}"))
                                .style(CardStyle::Sunken)
                                .pad(8.0)
                                .selected(is_sel)
                                .child(
                                    el().w_full()
                                        .h(64.0)
                                        .radius(t.radii.small)
                                        .clip()
                                        .child(vector_art_banner(
                                            cx,
                                            180.0,
                                            64.0,
                                            tone,
                                            idx,
                                            Some(asset.kind.icon()),
                                        ))
                                        .child(
                                            el().absolute()
                                                .right(6.0)
                                                .top(6.0)
                                                .size(18.0, 18.0)
                                                .radius(t.radii.pill)
                                                .fill(if is_sel {
                                                    c.accent
                                                } else {
                                                    c.raised.with_alpha(0.86)
                                                })
                                                .border(
                                                    1.0,
                                                    if is_sel { c.accent } else { mark_border(t) },
                                                )
                                                .center()
                                                .child(if is_sel {
                                                    icon(Builtin::Check)
                                                        .size(11.0)
                                                        .color(c.on_accent)
                                                        .el()
                                                } else {
                                                    el().size(0.0, 0.0)
                                                }),
                                        ),
                                )
                                .child(
                                    text(asset.name.clone())
                                        .font_size(t.text.sm.size)
                                        .weight(t.text.weight.medium)
                                        .color(c.text_strong)
                                        .max_lines(1),
                                )
                                .child(
                                    row()
                                        .w_full()
                                        .align(Align::Center)
                                        .gap(6.0)
                                        .child(
                                            text(
                                                asset
                                                    .dimensions
                                                    .clone()
                                                    .filter(|_| !narrow)
                                                    .unwrap_or_else(|| {
                                                        asset.kind.label().to_string()
                                                    }),
                                            )
                                            .grow(1.0)
                                            .font_size(t.text.xs.size)
                                            .family(Family::Mono)
                                            .color(c.text_muted)
                                            .max_lines(1),
                                        )
                                        .child(
                                            text(asset.size.clone())
                                                .font_size(t.text.xs.size)
                                                .family(Family::Mono)
                                                .color(c.text_muted)
                                                .shrink(0.0),
                                        ),
                                );
                            // Two on a line have no room for its size on screen by its size on
                            // disk.
                            if narrow && let Some(d) = &asset.dimensions {
                                card = card.child(
                                    text(d.clone())
                                        .font_size(t.text.xs.size)
                                        .family(Family::Mono)
                                        .color(c.text_muted)
                                        .max_lines(1),
                                );
                            }

                            if let Some(ref on_sel) = self.on_toggle_select {
                                let f = Rc::clone(on_sel);
                                card = card.on_press(
                                    format!("{} ({})", asset.name, asset.size),
                                    move |s, a| f(s, a, aid.clone()),
                                );
                            }
                            grid_row = grid_row.child(card.build(cx).w(0.0).grow(1.0).gap(6.0));
                        }
                        for _ in chunk.len()..cols {
                            grid_row = grid_row.child(el().w(0.0).grow(1.0));
                        }
                        grid = grid.child(grid_row);
                    }
                    grid
                }
                MediaViewMode::List => {
                    let narrow = is_narrow(cx);
                    let mut list = col().w_full().gap(4.0);
                    for &idx in &filtered_indices {
                        let asset = &self.assets[idx];
                        let aid = asset.id.clone();
                        let is_sel = self.selected.contains(&aid);
                        let tone = asset.tone.unwrap_or_else(|| asset.kind.tone());

                        let name = text(asset.name.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .max_lines(1);
                        let name = if narrow {
                            // What has no room beside the name goes under it.
                            let kind = asset.kind.label();
                            let about = match &asset.dimensions {
                                Some(d) => format!("{kind} · {d}"),
                                None => kind.to_string(),
                            };
                            col().w(0.0).gap(2.0).child(name).child(
                                text(about)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted)
                                    .max_lines(1),
                            )
                        } else {
                            name
                        };
                        let item_row = row()
                            .w_full()
                            .h(if narrow { 50.0 } else { 38.0 })
                            .pad_xy(10.0, 0.0)
                            .gap(10.0)
                            .align(Align::Center)
                            .child(
                                el().size(16.0, 16.0)
                                    .radius(t.radii.small)
                                    .fill(if is_sel { c.accent } else { c.raised })
                                    .border(1.0, if is_sel { c.accent } else { mark_border(t) })
                                    .center()
                                    .shrink(0.0)
                                    .child(if is_sel {
                                        icon(Builtin::Check).size(10.0).color(c.on_accent).el()
                                    } else {
                                        el().size(0.0, 0.0)
                                    }),
                            )
                            .child(
                                el().size(24.0, 24.0)
                                    .radius(t.radii.small)
                                    .fill(tone_tint(t, tone))
                                    .center()
                                    .shrink(0.0)
                                    .child(
                                        icon(asset.kind.icon())
                                            .size(13.0)
                                            .color(tone_ink(t, tone))
                                            .el(),
                                    ),
                            )
                            .child(name.grow(1.0))
                            .children((!narrow).then(|| {
                                Tag::new(asset.kind.label())
                                    .tone(tone)
                                    .size(TagSize::Small)
                                    .build(cx)
                            }))
                            .children((!narrow).then(|| {
                                text(asset.dimensions.clone().unwrap_or_default())
                                    .font_size(t.text.xs.size)
                                    .family(Family::Mono)
                                    .color(c.text_muted)
                                    .shrink(0.0)
                            }))
                            .child(
                                text(asset.size.clone())
                                    .font_size(t.text.xs.size)
                                    .family(Family::Mono)
                                    .color(c.text_muted)
                                    .shrink(0.0),
                            );

                        let mut item = Card::new()
                            .key(format!("{k}:asset-{aid}"))
                            .style(CardStyle::Sunken)
                            .pad(0.0)
                            .selected(is_sel)
                            .child(item_row);
                        if let Some(ref on_sel) = self.on_toggle_select {
                            let f = Rc::clone(on_sel);
                            item = item.on_press(
                                format!("{} ({})", asset.name, asset.size),
                                move |s, a| f(s, a, aid.clone()),
                            );
                        }
                        list = list.child(item.build(cx).w_full().radius(t.radii.small));
                    }
                    list
                }
            }
        };

        // Footer bar with selection count + optional Clear button
        let sel_count = self.selected.len();
        let mut footer = row().w_full().align(Align::Center).gap(8.0).child(
            text(format!(
                "{sel_count} selected · {} of {} assets",
                filtered_indices.len(),
                self.assets.len()
            ))
            .key(format!("{k}:summary"))
            .grow(1.0)
            .font_size(t.text.xs.size)
            .family(Family::Mono)
            .color(c.text_muted),
        );
        if sel_count > 0
            && let Some(on_clear) = self.on_clear_selection
        {
            footer = footer.child(
                Button::new(format!("{k}:clear-sel"), "Clear")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| on_clear(s, a))
                    .build(cx)
                    .label("Clear selection"),
            );
        }

        let mut root = card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .w_full()
                .pad(t.spacing.s3)
                .gap(10.0)
                .child(top_bar)
                .child(filter_row),
        );
        if let Some(up) = upload_row {
            root = root.child(up);
        }
        root.child(body).child(footer)
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_timecode_handles_zero_normal_negative_nan_and_large() {
        assert_eq!(fmt_timecode(0.0), "00:00.00");
        assert_eq!(fmt_timecode(1_500.0), "00:01.50");
        assert_eq!(fmt_timecode(65_420.0), "01:05.42");
        assert_eq!(fmt_timecode(-1200.0), "00:00.00");
        assert_eq!(fmt_timecode(f64::NAN), "00:00.00");
        assert_eq!(fmt_timecode(f64::INFINITY), "00:00.00");
        assert_eq!(fmt_timecode(3_723_450.0), "62:03.45");
    }

    #[test]
    fn filter_media_assets_filters_by_kind_and_query() {
        let assets = vec![
            MediaAsset::new("a1", "hero-render.png", MediaKind::Image, "2.4 MB")
                .dimensions("2400 × 1600"),
            MediaAsset::new("a2", "launch-cut.mp4", MediaKind::Video, "18.2 MB")
                .dimensions("01:14"),
            MediaAsset::new("a3", "ambient-bed.wav", MediaKind::Audio, "6.1 MB")
                .dimensions("02:40"),
            MediaAsset::new("a4", "brand-spec.pdf", MediaKind::Document, "1.1 MB")
                .dimensions("14 pages"),
        ];

        assert_eq!(filter_media_assets(&assets, None, ""), vec![0, 1, 2, 3]);
        assert_eq!(
            filter_media_assets(&assets, Some(MediaKind::Video), ""),
            vec![1]
        );
        assert_eq!(filter_media_assets(&assets, None, "HERO"), vec![0]);
        assert_eq!(filter_media_assets(&assets, None, "2400"), vec![0]);
        assert_eq!(filter_media_assets(&assets, None, "18.2"), vec![1]);
        assert_eq!(
            filter_media_assets(&assets, Some(MediaKind::Audio), "hero"),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn peer_cursor_and_scrubber_block_guard_non_finite_inputs() {
        let p = PeerCursorData::new("p1", "Ada", f32::NAN, 4.5);
        assert_eq!(p.x, 0.5);
        assert_eq!(p.y, 1.0);

        let b = ScrubberBlock::new("b1", "Intro", -500.0, f64::NAN);
        assert_eq!(b.start_ms, 0.0);
        assert_eq!(b.end_ms, 0.0);
    }
}
