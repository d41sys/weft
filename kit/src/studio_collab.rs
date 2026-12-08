//! Studio, media, and collaborative desktop components:
//! [`TransformHandles`], [`SnapGuides`], [`Scrubber`], [`PhotoViewer`], [`PeerCursor`],
//! [`PeerCursorStage`], [`OgCard`], and [`MediaLibrary`].
//!
//! Every component settles strictly to `0 Hz` idle CPU (no unconditional `cx.phase` loops) and
//! guards all numeric coordinates, dimensions, and timecodes against `NaN` / non-finite inputs.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Cap, Color, ColorExt, Cursor, Cx, DragEvent, El, Family, Join, Justify,
    Key, KeyEvent, Path, Placement, Point, Rect, Role, col, el, icon, overlay, path, row, text,
};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Action, Handler, control_border, dialog_enter, dialog_exit, held, held_surface, hover,
    hover_selected, hover_surface, pressable, quick, scrim_for, selected_fill, slip_spring,
    tone_color, tone_ink, tone_tint,
};
use crate::progress::{ProgressBar, Skeleton};
use crate::search::{SearchBar, fuzzy_match};
use crate::tag::Tag;
use crate::tag::TagSize;

/// Sanitizes an `f32`, replacing `NaN` or infinite values with `fallback`.
#[inline]
fn finite_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

/// Sanitizes an `f64`, replacing `NaN` or infinite values with `fallback`.
#[inline]
fn finite_f64(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v } else { fallback }
}

/// Normalizes a rotation angle in degrees into `(-180.0, 180.0]`.
#[inline]
fn normalize_deg(deg: f32) -> f32 {
    let d = finite_f32(deg, 0.0) % 360.0;
    if d > 180.0 {
        d - 360.0
    } else if d <= -180.0 {
        d + 360.0
    } else if d.abs() < 1e-4 {
        0.0
    } else {
        d
    }
}

/// Appends a dashed line segment from `a` to `b` onto `p`.
fn push_dashed_line(p: &mut Path, a: Point, b: Point, dash: f32, gap: f32) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = (dx * dx + dy * dy).sqrt();
    if !len.is_finite() || len < 0.5 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let step = (dash + gap).max(2.0);
    let mut dist = 0.0;
    while dist < len {
        let seg_end = (dist + dash).min(len);
        p.move_to(Point::new(a.x + ux * dist, a.y + uy * dist));
        p.line_to(Point::new(a.x + ux * seg_end, a.y + uy * seg_end));
        dist += step;
    }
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
// 1. TransformHandles + SnapGuides + CanvasBox + snap_canvas_box
// ---------------------------------------------------------------------------

/// Axis-aligned canvas rectangle with an optional rotation angle in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasBox {
    /// Left X offset on the spatial stage in logical px.
    pub x: f32,
    /// Top Y offset on the spatial stage in logical px.
    pub y: f32,
    /// Box width in logical px.
    pub w: f32,
    /// Box height in logical px.
    pub h: f32,
    /// Rotation angle in degrees, normalized to `(-180.0, 180.0]`.
    pub rotation_deg: f32,
}

impl CanvasBox {
    /// Creates a `CanvasBox`, guarding non-finite inputs and clamping dimensions to `>= 16.0`.
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> CanvasBox {
        CanvasBox {
            x: finite_f32(x, 0.0),
            y: finite_f32(y, 0.0),
            w: finite_f32(w, 64.0).max(16.0),
            h: finite_f32(h, 48.0).max(16.0),
            rotation_deg: 0.0,
        }
    }

    /// Sets the rotation angle in degrees (normalized to `(-180.0, 180.0]`).
    pub fn rotation(mut self, deg: f32) -> Self {
        self.rotation_deg = normalize_deg(deg);
        self
    }

    /// Returns the right edge (`x + w`).
    #[inline]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// Returns the bottom edge (`y + h`).
    #[inline]
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Returns the horizontal center (`x + w * 0.5`).
    #[inline]
    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }

    /// Returns the vertical center (`y + h * 0.5`).
    #[inline]
    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }

    /// Returns a copy with all non-finite coordinates replaced by `0.0` and dimensions `>= 0.0`.
    pub fn sanitized(self) -> CanvasBox {
        CanvasBox {
            x: finite_f32(self.x, 0.0),
            y: finite_f32(self.y, 0.0),
            w: finite_f32(self.w, 0.0).max(0.0),
            h: finite_f32(self.h, 0.0).max(0.0),
            rotation_deg: normalize_deg(self.rotation_deg),
        }
    }

    #[inline]
    fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && self.w > 0.0
            && self.h > 0.0
    }
}

/// Orientation of a [`SnapGuide`] alignment line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapAxis {
    /// Vertical line at a constant X coordinate.
    Vertical,
    /// Horizontal line at a constant Y coordinate.
    Horizontal,
}

/// One spatial alignment guide produced by [`snap_canvas_box`] and rendered by [`SnapGuides`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapGuide {
    /// Whether the guide runs vertically (X-aligned) or horizontally (Y-aligned).
    pub axis: SnapAxis,
    /// Constant X coordinate (for `Vertical`) or Y coordinate (for `Horizontal`).
    pub position: f32,
    /// Start coordinate along the perpendicular axis.
    pub start: f32,
    /// End coordinate along the perpendicular axis.
    pub end: f32,
    /// Optional spacing distance in pixels between the aligned boxes when non-overlapping.
    pub gap_px: Option<f32>,
    /// Midpoint coordinate along the perpendicular axis where the gap badge should be placed.
    pub gap_mid: Option<f32>,
}

/// Snaps `moving` against `targets`' edges and centers within `threshold` logical pixels,
/// returning the snapped [`CanvasBox`] and all active [`SnapGuide`] alignment lines.
///
/// Non-finite or non-positive boxes or thresholds are handled gracefully without panicking or
/// propagating `NaN` (returning the sanitized `moving` box and an empty guide list).
pub fn snap_canvas_box(
    moving: CanvasBox,
    targets: &[CanvasBox],
    threshold: f32,
) -> (CanvasBox, Vec<SnapGuide>) {
    if !moving.is_valid() || !threshold.is_finite() || threshold < 0.0 {
        return (moving.sanitized(), Vec::new());
    }

    let valid_targets: Vec<CanvasBox> = targets.iter().copied().filter(|t| t.is_valid()).collect();
    if valid_targets.is_empty() {
        return (moving.sanitized(), Vec::new());
    }

    let mut snapped = moving.sanitized();

    // Find smallest horizontal offset within threshold.
    let m_xs = [snapped.x, snapped.cx(), snapped.right()];
    let mut best_dx: Option<f32> = None;
    for t in &valid_targets {
        let t_xs = [t.x, t.cx(), t.right()];
        for &mx in &m_xs {
            for &tx in &t_xs {
                let d = tx - mx;
                if d.abs() <= threshold && best_dx.is_none_or(|cur| d.abs() < cur.abs()) {
                    best_dx = Some(d);
                }
            }
        }
    }
    if let Some(dx) = best_dx {
        snapped.x += dx;
    }

    // Find smallest vertical offset within threshold.
    let m_ys = [snapped.y, snapped.cy(), snapped.bottom()];
    let mut best_dy: Option<f32> = None;
    for t in &valid_targets {
        let t_ys = [t.y, t.cy(), t.bottom()];
        for &my in &m_ys {
            for &ty in &t_ys {
                let d = ty - my;
                if d.abs() <= threshold && best_dy.is_none_or(|cur| d.abs() < cur.abs()) {
                    best_dy = Some(d);
                }
            }
        }
    }
    if let Some(dy) = best_dy {
        snapped.y += dy;
    }

    // Collect deduplicated alignment guides for all aligned edges/centers.
    let eps = 0.5_f32;
    let mut guides: Vec<SnapGuide> = Vec::new();
    let s_xs = [snapped.x, snapped.cx(), snapped.right()];
    let s_ys = [snapped.y, snapped.cy(), snapped.bottom()];

    let mut push_guide = |axis: SnapAxis,
                          pos: f32,
                          start: f32,
                          end: f32,
                          gap_px: Option<f32>,
                          gap_mid: Option<f32>| {
        if let Some(existing) = guides
            .iter_mut()
            .find(|g| g.axis == axis && (g.position - pos).abs() < 0.75)
        {
            existing.start = existing.start.min(start);
            existing.end = existing.end.max(end);
            match (existing.gap_px, gap_px) {
                (Some(a), Some(b)) if b < a => {
                    existing.gap_px = Some(b);
                    existing.gap_mid = gap_mid;
                }
                (None, Some(b)) => {
                    existing.gap_px = Some(b);
                    existing.gap_mid = gap_mid;
                }
                _ => {}
            }
        } else {
            guides.push(SnapGuide {
                axis,
                position: pos,
                start,
                end,
                gap_px,
                gap_mid,
            });
        }
    };

    for t in &valid_targets {
        let t_xs = [t.x, t.cx(), t.right()];
        let (v_gap_opt, v_mid_opt) = if t.y - snapped.bottom() > 0.5 {
            (
                Some((t.y - snapped.bottom()).round()),
                Some((snapped.bottom() + t.y) * 0.5),
            )
        } else if snapped.y - t.bottom() > 0.5 {
            (
                Some((snapped.y - t.bottom()).round()),
                Some((t.bottom() + snapped.y) * 0.5),
            )
        } else {
            (None, None)
        };
        for &sx in &s_xs {
            for &tx in &t_xs {
                if (sx - tx).abs() <= eps {
                    push_guide(
                        SnapAxis::Vertical,
                        tx,
                        snapped.y.min(t.y),
                        snapped.bottom().max(t.bottom()),
                        v_gap_opt,
                        v_mid_opt,
                    );
                }
            }
        }

        let t_ys = [t.y, t.cy(), t.bottom()];
        let (h_gap_opt, h_mid_opt) = if t.x - snapped.right() > 0.5 {
            (
                Some((t.x - snapped.right()).round()),
                Some((snapped.right() + t.x) * 0.5),
            )
        } else if snapped.x - t.right() > 0.5 {
            (
                Some((snapped.x - t.right()).round()),
                Some((t.right() + snapped.x) * 0.5),
            )
        } else {
            (None, None)
        };
        for &sy in &s_ys {
            for &ty in &t_ys {
                if (sy - ty).abs() <= eps {
                    push_guide(
                        SnapAxis::Horizontal,
                        ty,
                        snapped.x.min(t.x),
                        snapped.right().max(t.right()),
                        h_gap_opt,
                        h_mid_opt,
                    );
                }
            }
        }
    }

    (snapped, guides)
}

/// Overlay renderer for spatial alignment [`SnapGuide`] lines and pixel-gap distance badges.
pub struct SnapGuides {
    guides: Vec<SnapGuide>,
    width: f32,
    height: f32,
    tone: Tone,
}

impl SnapGuides {
    /// Creates a snap-guide overlay sized to `(width, height)`.
    pub fn new(guides: impl IntoIterator<Item = SnapGuide>, width: f32, height: f32) -> SnapGuides {
        SnapGuides {
            guides: guides.into_iter().collect(),
            width: finite_f32(width, 320.0).max(16.0),
            height: finite_f32(height, 180.0).max(16.0),
            tone: Tone::Danger,
        }
    }

    /// Sets the semantic accent tone for alignment lines and gap pills (default [`Tone::Danger`]).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Builds the pointer-transparent snap-guides overlay element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let color = tone_color(t, self.tone);
        let ink = if self.tone == Tone::Accent {
            c.on_accent
        } else {
            Color::WHITE
        };
        let w = self.width;
        let h = self.height;
        let vb = Rect::new(0.0, 0.0, w, h);

        let mut dashed = Path::new();
        let mut solid_caps = Path::new();
        let mut layer = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(w, h)
            .clip()
            .a11y_hidden(true);

        let mut shown_v_gap = false;
        let mut shown_h_gap = false;

        for g in &self.guides {
            if !g.position.is_finite() || !g.start.is_finite() || !g.end.is_finite() {
                continue;
            }
            match g.axis {
                SnapAxis::Vertical => {
                    let x = g.position.clamp(0.5, w - 0.5);
                    let y0 = g.start.clamp(0.0, h);
                    let y1 = g.end.clamp(0.0, h);
                    push_dashed_line(&mut dashed, Point::new(x, y0), Point::new(x, y1), 5.0, 3.0);
                    solid_caps.move_to(Point::new((x - 3.5).max(0.0), y0));
                    solid_caps.line_to(Point::new((x + 3.5).min(w), y0));
                    solid_caps.move_to(Point::new((x - 3.5).max(0.0), y1));
                    solid_caps.line_to(Point::new((x + 3.5).min(w), y1));

                    if !shown_v_gap
                        && let Some(gap) = g.gap_px
                        && gap.is_finite()
                        && gap > 0.0
                    {
                        shown_v_gap = true;
                        let cy = g.gap_mid.unwrap_or((y0 + y1) * 0.5);
                        let mid_y = (cy - 9.0).clamp(4.0, (h - 22.0).max(4.0));
                        let pill_x = if x + 52.0 > w {
                            (x - 48.0).max(4.0)
                        } else {
                            x + 6.0
                        };
                        layer = layer.child(
                            row()
                                .absolute()
                                .left(pill_x)
                                .top(mid_y)
                                .h(18.0)
                                .pad_xy(5.0, 0.0)
                                .align(Align::Center)
                                .radius(t.radii.small)
                                .fill(color)
                                .child(
                                    text(format!("{gap:.0} px"))
                                        .font_size(t.text.xs.size)
                                        .family(Family::Mono)
                                        .weight(t.text.weight.semibold)
                                        .color(ink),
                                ),
                        );
                    }
                }
                SnapAxis::Horizontal => {
                    let y = g.position.clamp(0.5, h - 0.5);
                    let x0 = g.start.clamp(0.0, w);
                    let x1 = g.end.clamp(0.0, w);
                    push_dashed_line(&mut dashed, Point::new(x0, y), Point::new(x1, y), 5.0, 3.0);
                    solid_caps.move_to(Point::new(x0, (y - 3.5).max(0.0)));
                    solid_caps.line_to(Point::new(x0, (y + 3.5).min(h)));
                    solid_caps.move_to(Point::new(x1, (y - 3.5).max(0.0)));
                    solid_caps.line_to(Point::new(x1, (y + 3.5).min(h)));

                    if !shown_h_gap
                        && let Some(gap) = g.gap_px
                        && gap.is_finite()
                        && gap > 0.0
                    {
                        shown_h_gap = true;
                        let cx_gap = g.gap_mid.unwrap_or((x0 + x1) * 0.5);
                        let mid_x = (cx_gap - 24.0).clamp(4.0, (w - 52.0).max(4.0));
                        let pill_y = if y - 22.0 < 4.0 {
                            (y + 5.0).min((h - 22.0).max(4.0))
                        } else {
                            y - 22.0
                        };
                        layer = layer.child(
                            row()
                                .absolute()
                                .left(mid_x)
                                .top(pill_y)
                                .h(18.0)
                                .pad_xy(5.0, 0.0)
                                .align(Align::Center)
                                .radius(t.radii.small)
                                .fill(color)
                                .child(
                                    text(format!("{gap:.0} px"))
                                        .font_size(t.text.xs.size)
                                        .family(Family::Mono)
                                        .weight(t.text.weight.semibold)
                                        .color(ink),
                                ),
                        );
                    }
                }
            }
        }

        layer
            .child(
                path(dashed)
                    .view_box(vb)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .path_stroke(color, 1.25)
                    .stroke_cap(Cap::Round),
            )
            .child(
                path(solid_caps)
                    .view_box(vb)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .path_stroke(color, 1.5)
                    .stroke_cap(Cap::Round),
            )
    }
}

/// Interactive spatial canvas stage with 8-point transform resize handles, rotation stem/knob,
/// live dimension/angle HUD pill, keyboard Arrow nudge, and [`SnapGuides`] alignment overlays.
pub struct TransformHandles<S> {
    key: Key,
    label: String,
    selection: CanvasBox,
    targets: Vec<(String, CanvasBox)>,
    stage_w: f32,
    stage_h: f32,
    snap_threshold: f32,
    selection_label: String,
    on_change: Option<Handler<S, CanvasBox>>,
}

impl<S: 'static> TransformHandles<S> {
    /// Creates an interactive transform canvas controlling `selection`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        selection: CanvasBox,
    ) -> TransformHandles<S> {
        TransformHandles {
            key: key.into(),
            label: label.into(),
            selection: selection.sanitized(),
            targets: Vec::new(),
            stage_w: 520.0,
            stage_h: 244.0,
            snap_threshold: 10.0,
            selection_label: "Hero Frame".to_string(),
            on_change: None,
        }
    }

    /// Adds reference artboards/siblings on the stage that `selection` snaps against.
    pub fn targets(
        mut self,
        targets: impl IntoIterator<Item = (impl Into<String>, CanvasBox)>,
    ) -> Self {
        self.targets = targets
            .into_iter()
            .map(|(name, b)| (name.into(), b.sanitized()))
            .collect();
        self
    }

    /// Sets the spatial stage dimensions in logical pixels.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.stage_w = finite_f32(width, 520.0).clamp(240.0, 1200.0);
        self.stage_h = finite_f32(height, 244.0).clamp(160.0, 720.0);
        self
    }

    /// Sets the magnetic snap threshold in logical pixels (default `10.0`).
    pub fn snap_threshold(mut self, px: f32) -> Self {
        self.snap_threshold = finite_f32(px, 10.0).max(0.0);
        self
    }

    /// Sets the display title rendered inside the selected frame.
    pub fn selection_label(mut self, label: impl Into<String>) -> Self {
        self.selection_label = label.into();
        self
    }

    /// Called whenever the box is moved, resized, rotated, or snapped.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, CanvasBox) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the interactive transform handles stage element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let sw = self.stage_w;
        let sh = self.stage_h;
        let threshold = self.snap_threshold;

        let target_boxes: Vec<CanvasBox> = self.targets.iter().map(|(_, b)| *b).collect();
        let mut current = self.selection;
        current.w = current.w.clamp(36.0, (sw - 24.0).max(36.0));
        current.h = current.h.clamp(28.0, (sh - 32.0).max(28.0));
        current.x = current.x.clamp(8.0, (sw - current.w - 8.0).max(8.0));
        current.y = current.y.clamp(24.0, (sh - current.h - 24.0).max(24.0));

        let (_, active_guides) = snap_canvas_box(current, &target_boxes, 0.5);

        let clamp_and_snap = move |mut cand: CanvasBox, targets: &[CanvasBox]| -> CanvasBox {
            cand.w = cand.w.clamp(48.0, (sw - 24.0).max(48.0));
            cand.h = cand.h.clamp(36.0, (sh - 40.0).max(36.0));
            cand.x = cand.x.clamp(8.0, (sw - cand.w - 8.0).max(8.0));
            cand.y = cand.y.clamp(24.0, (sh - cand.h - 24.0).max(24.0));
            let (snapped, _) = snap_canvas_box(cand, targets, threshold);
            CanvasBox {
                x: snapped.x.clamp(8.0, (sw - snapped.w - 8.0).max(8.0)),
                y: snapped.y.clamp(24.0, (sh - snapped.h - 24.0).max(24.0)),
                w: snapped.w,
                h: snapped.h,
                rotation_deg: normalize_deg(cand.rotation_deg),
            }
        };

        // Subtle architectural stage grid
        let mut grid_path = Path::new();
        let step = 24.0;
        let mut gx = step;
        while gx < sw {
            grid_path.move_to(Point::new(gx, 0.0));
            grid_path.line_to(Point::new(gx, sh));
            gx += step;
        }
        let mut gy = step;
        while gy < sh {
            grid_path.move_to(Point::new(0.0, gy));
            grid_path.line_to(Point::new(sw, gy));
            gy += step;
        }

        let mut stage = card_frame(
            t,
            CardStyle::Sunken,
            el().key(format!("{k}:stage"))
                .role(Role::Group)
                .label(format!(
                    "{} ({:.0}x{:.0} at {:.0},{:.0})",
                    self.label, current.w, current.h, current.x, current.y
                ))
                .size(sw, sh)
                .clip()
                .child(
                    path(grid_path)
                        .view_box(Rect::new(0.0, 0.0, sw, sh))
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(sw, sh)
                        .path_stroke(
                            c.line
                                .with_alpha(if t.scheme.is_dark() { 0.45 } else { 0.55 }),
                            1.0,
                        )
                        .a11y_hidden(true),
                ),
        );

        // Keyboard arrow nudge + drag repositioning on the stationary stage
        if let Some(cb) = &self.on_change {
            let cb_k = Rc::clone(cb);
            let cb_d = Rc::clone(cb);
            let targets_k = target_boxes.clone();
            let targets_d = target_boxes.clone();
            stage = stage
                .focusable()
                .focus_ring(c.focus_ring)
                .cursor(Cursor::Grab)
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let next = CanvasBox {
                        x: ev.at.x - current.w * 0.5,
                        y: ev.at.y - current.h * 0.5,
                        w: current.w,
                        h: current.h,
                        rotation_deg: current.rotation_deg,
                    };
                    cb_d(s, a, clamp_and_snap(next, &targets_d));
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let delta = if ev.mods.shift { 12.0 } else { 4.0 };
                    let mut next = current;
                    match ev.key.as_str() {
                        "ArrowLeft" => next.x -= delta,
                        "ArrowRight" => next.x += delta,
                        "ArrowUp" => next.y -= delta,
                        "ArrowDown" => next.y += delta,
                        "[" => next.rotation_deg = normalize_deg(next.rotation_deg - 15.0),
                        "]" => next.rotation_deg = normalize_deg(next.rotation_deg + 15.0),
                        _ => return false,
                    }
                    cb_k(s, a, clamp_and_snap(next, &targets_k));
                    true
                });
        }

        // Reference target artboards
        for (idx, (name, tb)) in self.targets.iter().enumerate() {
            stage = stage.child(
                col()
                    .key(format!("{k}:target-{idx}"))
                    .absolute()
                    .left(tb.x)
                    .top(tb.y)
                    .size(tb.w, tb.h)
                    .pad(8.0)
                    .gap(4.0)
                    .fill(
                        c.raised
                            .with_alpha(if t.scheme.is_dark() { 0.72 } else { 0.86 }),
                    )
                    .border(1.0, c.line_strong)
                    .radius(t.radii.small)
                    .a11y_hidden(true)
                    .child(
                        text(name.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted)
                            .max_lines(1),
                    )
                    .child(
                        text(format!("{:.0} × {:.0}", tb.w, tb.h))
                            .font_size(t.text.xs.size)
                            .family(Family::Mono)
                            .color(c.text_muted)
                            .max_lines(1),
                    ),
            );
        }

        // Active SnapGuides overlay
        if !active_guides.is_empty() {
            stage = stage.child(
                SnapGuides::new(active_guides.clone(), sw, sh)
                    .tone(Tone::Danger)
                    .build(cx),
            );
        }

        // Rotation stem + knob drawn via GPU vector Path above the selected frame
        let stem_top = (current.y - 20.0).max(4.0);
        let stem_cx = current.cx();
        let mut rot_path = Path::new();
        rot_path.move_to(Point::new(stem_cx, current.y));
        rot_path.line_to(Point::new(stem_cx, stem_top + 4.5));
        rot_path.arc(
            Point::new(stem_cx, stem_top + 4.5),
            4.5,
            4.5,
            0.0,
            std::f32::consts::TAU,
        );
        stage = stage.child(
            path(rot_path)
                .view_box(Rect::new(0.0, 0.0, sw, sh))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(sw, sh)
                .path_stroke(c.accent, 1.5)
                .stroke_cap(Cap::Round)
                .a11y_hidden(true),
        );

        // Selected CanvasBox body
        let rot_text = format!("{:.0}°", current.rotation_deg);
        let box_fill = if t.scheme.is_dark() {
            c.raised.mix(c.accent, 0.14)
        } else {
            c.raised.mix(c.accent, 0.08)
        };
        stage = stage.child(
            col()
                .key(format!("{k}:box"))
                .absolute()
                .left(current.x)
                .top(current.y)
                .size(current.w, current.h)
                .pad(8.0)
                .justify(Justify::Center)
                .align(Align::Center)
                .gap(2.0)
                .fill(box_fill)
                .border(1.5, c.accent)
                .radius(t.radii.small)
                .child(
                    text(self.selection_label)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .max_lines(1),
                )
                .child(
                    text(format!("x:{:.0} y:{:.0}", current.x, current.y))
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .color(c.text_muted)
                        .max_lines(1),
                ),
        );

        // Interactive rotation knob button sitting over the vector knob
        {
            let mut rot_btn = el()
                .key(format!("{k}:rot-knob"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label("Rotate selection +15 degrees")
                .absolute()
                .left((stem_cx - 7.0).clamp(2.0, sw - 16.0))
                .top((stem_top - 2.0).clamp(2.0, sh - 16.0))
                .size(14.0, 14.0)
                .radius(t.radii.pill)
                .fill(c.raised)
                .hover_fill(hover_surface(t, c.raised))
                .border(1.5, c.accent)
                .animate(quick(t));
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                let targets = target_boxes.clone();
                rot_btn = rot_btn.on_press_with(move |s, a| {
                    let mut next = current;
                    next.rotation_deg = normalize_deg(next.rotation_deg + 15.0);
                    cb(s, a, clamp_and_snap(next, &targets));
                });
            }
            stage = stage.child(pressable(t, rot_btn, false));
        }

        // 8-point resize handles (NW, N, NE, E, SE, S, SW, W)
        struct ResizeHandleSpec {
            id: &'static str,
            label: &'static str,
            x: f32,
            y: f32,
            dx: f32,
            dy: f32,
            dw: f32,
            dh: f32,
        }
        let handles = [
            ResizeHandleSpec {
                id: "nw",
                label: "Resize north-west",
                x: current.x,
                y: current.y,
                dx: -8.0,
                dy: -8.0,
                dw: 8.0,
                dh: 8.0,
            },
            ResizeHandleSpec {
                id: "n",
                label: "Resize north",
                x: current.cx(),
                y: current.y,
                dx: 0.0,
                dy: -8.0,
                dw: 0.0,
                dh: 8.0,
            },
            ResizeHandleSpec {
                id: "ne",
                label: "Resize north-east",
                x: current.right(),
                y: current.y,
                dx: 0.0,
                dy: -8.0,
                dw: 8.0,
                dh: 8.0,
            },
            ResizeHandleSpec {
                id: "e",
                label: "Resize east",
                x: current.right(),
                y: current.cy(),
                dx: 0.0,
                dy: 0.0,
                dw: 8.0,
                dh: 0.0,
            },
            ResizeHandleSpec {
                id: "se",
                label: "Resize south-east",
                x: current.right(),
                y: current.bottom(),
                dx: 0.0,
                dy: 0.0,
                dw: 8.0,
                dh: 8.0,
            },
            ResizeHandleSpec {
                id: "s",
                label: "Resize south",
                x: current.cx(),
                y: current.bottom(),
                dx: 0.0,
                dy: 0.0,
                dw: 0.0,
                dh: 8.0,
            },
            ResizeHandleSpec {
                id: "sw",
                label: "Resize south-west",
                x: current.x,
                y: current.bottom(),
                dx: -8.0,
                dy: 0.0,
                dw: 8.0,
                dh: 8.0,
            },
            ResizeHandleSpec {
                id: "w",
                label: "Resize west",
                x: current.x,
                y: current.cy(),
                dx: -8.0,
                dy: 0.0,
                dw: 8.0,
                dh: 0.0,
            },
        ];
        for h in handles {
            let mut h_el = el()
                .key(format!("{k}:h-{}", h.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(h.label)
                .absolute()
                .left((h.x - 4.5).clamp(1.0, sw - 10.0))
                .top((h.y - 4.5).clamp(1.0, sh - 10.0))
                .size(9.0, 9.0)
                .radius(t.radii.small)
                .fill(c.raised)
                .hover_fill(c.accent)
                .border(1.5, c.accent)
                .animate(quick(t));
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                let targets = target_boxes.clone();
                h_el = h_el.on_press_with(move |s, a| {
                    let next = CanvasBox {
                        x: current.x + h.dx,
                        y: current.y + h.dy,
                        w: current.w + h.dw,
                        h: current.h + h.dh,
                        rotation_deg: current.rotation_deg,
                    };
                    cb(s, a, clamp_and_snap(next, &targets));
                });
            }
            stage = stage.child(pressable(t, h_el, false));
        }

        // Dimension & rotation HUD pill below the selected box
        let hud_label = format!("{:.0} × {:.0} · {rot_text}", current.w, current.h);
        let hud_w = 114.0_f32;
        let hud_x = (current.cx() - hud_w * 0.5).clamp(6.0, (sw - hud_w - 6.0).max(6.0));
        let hud_y = if current.bottom() + 26.0 <= sh {
            current.bottom() + 8.0
        } else {
            (current.y - 24.0).max(4.0)
        };
        stage = stage.child(
            row()
                .key(format!("{k}:hud"))
                .absolute()
                .left(hud_x)
                .top(hud_y)
                .h(20.0)
                .pad_xy(7.0, 0.0)
                .align(Align::Center)
                .radius(t.radii.pill)
                .fill(c.accent)
                .a11y_hidden(true)
                .child(
                    text(hud_label)
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .weight(t.text.weight.semibold)
                        .color(c.on_accent),
                ),
        );

        // Footer control strip: deterministic nudge, rotate, and snap readout
        let mk_ctrl = |cid: &str, clabel: &str, glyph: Builtin, delta: (f32, f32, f32)| -> El<S> {
            let mut b = row()
                .key(format!("{k}:{cid}"))
                .role(Role::Button)
                .label(clabel)
                .size(26.0, 26.0)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.raised)
                .hover_fill(hover_surface(t, c.raised))
                .pressed_fill(held_surface(t, c.raised))
                .border(1.0, control_border(t))
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                .animate(quick(t))
                .child(icon(glyph).size(13.0).color(c.text_strong).el());
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                let targets = target_boxes.clone();
                b = b.on_press_with(move |s, a| {
                    let next = CanvasBox {
                        x: current.x + delta.0,
                        y: current.y + delta.1,
                        w: current.w,
                        h: current.h,
                        rotation_deg: normalize_deg(current.rotation_deg + delta.2),
                    };
                    cb(s, a, clamp_and_snap(next, &targets));
                });
            }
            pressable(t, b, false)
        };

        let guides_badge = if active_guides.is_empty() {
            Tag::new("Free move")
                .tone(Tone::Neutral)
                .size(TagSize::Small)
                .build(cx)
        } else {
            Tag::new(format!("{} snap", active_guides.len()))
                .tone(Tone::Danger)
                .size(TagSize::Small)
                .build(cx)
        };

        let controls = row()
            .w_full()
            .align(Align::Center)
            .gap(6.0)
            .child(mk_ctrl(
                "nudge-left",
                "Nudge left",
                Builtin::ArrowLeft,
                (-12.0, 0.0, 0.0),
            ))
            .child(mk_ctrl(
                "nudge-right",
                "Nudge right",
                Builtin::ArrowRight,
                (12.0, 0.0, 0.0),
            ))
            .child(mk_ctrl(
                "nudge-up",
                "Nudge up",
                Builtin::ArrowUp,
                (0.0, -12.0, 0.0),
            ))
            .child(mk_ctrl(
                "nudge-down",
                "Nudge down",
                Builtin::ArrowDown,
                (0.0, 12.0, 0.0),
            ))
            .child(mk_ctrl(
                "rot-ccw",
                "Rotate -15 degrees",
                Builtin::RotateCcw,
                (0.0, 0.0, -15.0),
            ))
            .child(el().grow(1.0))
            .child(guides_badge)
            .child(
                text(format!(
                    "X {:.0}  Y {:.0}  W {:.0}  H {:.0}",
                    current.x, current.y, current.w, current.h
                ))
                .font_size(t.text.xs.size)
                .family(Family::Mono)
                .color(c.text_muted)
                .shrink(0.0),
            );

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
                            text(self.label)
                                .grow(1.0)
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        )
                        .child(
                            text("Arrow keys nudge · Click handles resize")
                                .font_size(t.text.xs.size)
                                .color(c.text_muted)
                                .shrink(0.0),
                        ),
                )
                .child(stage)
                .child(controls),
        )
    }
}

// ---------------------------------------------------------------------------
// 2. Scrubber + ScrubberTrack + ScrubberBlock + fmt_timecode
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

/// Multi-track time-positioned clip/keyframe timeline scrubber with proportional time ruler,
/// playhead needle, `1×` / `2×` zoom controls, clip selection, and click/drag/keyboard seeking.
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
        }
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
        let win_start = (ph - win_span * 0.5).clamp(0.0, (dur - win_span).max(0.0));
        let win_end = (win_start + win_span).min(dur);
        let eff_span = (win_end - win_start).max(1.0);
        let ph_frac = ((ph - win_start) / eff_span).clamp(0.0, 1.0) as f32;

        // Top transport & zoom header bar
        let mut header = row().w_full().align(Align::Center).gap(8.0);
        if let Some(toggle) = self.on_toggle_play {
            let play_btn = row()
                .key(format!("{k}:play"))
                .role(Role::Button)
                .label(if self.playing { "Pause" } else { "Play" })
                .size(28.0, 28.0)
                .shrink(0.0)
                .center()
                .radius(t.radii.pill)
                .fill(c.accent)
                .hover_fill(c.accent_hover)
                .pressed_fill(held_surface(t, c.accent))
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                .animate(quick(t))
                .child(
                    icon(if self.playing {
                        Builtin::Pause
                    } else {
                        Builtin::Play
                    })
                    .size(13.0)
                    .color(c.on_accent)
                    .el(),
                )
                .on_press_with(move |s, a| toggle(s, a));
            header = header.child(pressable(t, play_btn, false));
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
        if let Some(ref on_seek) = self.on_seek {
            let s_prev = Rc::clone(on_seek);
            let s_next = Rc::clone(on_seek);
            let step_ms = (dur * 0.1).max(500.0);
            header = header
                .child(pressable(
                    t,
                    row()
                        .key(format!("{k}:seek-back"))
                        .role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .label("Step backward")
                        .size(24.0, 24.0)
                        .shrink(0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(Color::TRANSPARENT)
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .animate(quick(t))
                        .child(
                            icon(Builtin::ChevronLeft)
                                .size(13.0)
                                .color(c.text_strong)
                                .el(),
                        )
                        .on_press_with(move |s, a| s_prev(s, a, (ph - step_ms).clamp(0.0, dur))),
                    false,
                ))
                .child(pressable(
                    t,
                    row()
                        .key(format!("{k}:seek-fwd"))
                        .role(Role::Button)
                        .pressed_scale(crate::look::PRESS_SCALE)
                        .label("Step forward")
                        .size(24.0, 24.0)
                        .shrink(0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(Color::TRANSPARENT)
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .animate(quick(t))
                        .child(
                            icon(Builtin::ChevronRight)
                                .size(13.0)
                                .color(c.text_strong)
                                .el(),
                        )
                        .on_press_with(move |s, a| s_next(s, a, (ph + step_ms).clamp(0.0, dur))),
                    false,
                ));
        }

        // Zoom segmented pills (1× / 2×)
        let mut zoom_strip = row()
            .pad(2.0)
            .gap(2.0)
            .radius(t.radii.small)
            .fill(c.sunken)
            .border(1.0, c.line);
        for (zid, zlabel, zval) in [("zoom-1", "1×", 1.0_f32), ("zoom-2", "2×", 2.0_f32)] {
            let active = (self.zoom - zval).abs() < 0.25;
            let mut zb = row()
                .key(format!("{k}:{zid}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Zoom {zlabel}"))
                .checked(active)
                .h(22.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active { c.raised } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .animate(quick(t))
                .child(
                    text(zlabel)
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.text_strong } else { c.text_muted }),
                );
            if let Some(ref on_zoom) = self.on_zoom {
                let f = Rc::clone(on_zoom);
                zb = zb.on_press_with(move |s, a| f(s, a, zval));
            }
            zoom_strip = zoom_strip.child(pressable(t, zb, false));
        }
        header = header.child(zoom_strip);

        // Time ruler + track lanes
        let gutter_w = 104.0_f32;
        let ticks = 5usize;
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
            let secs = (ts / 1000.0).floor() as u64;
            let lbl = format!("{:02}:{:02}", secs / 60, secs % 60);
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
            .h(26.0)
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

        if let Some(ref on_seek) = self.on_seek {
            let cb_d = Rc::clone(on_seek);
            let cb_k = Rc::clone(on_seek);
            ruler_bar = ruler_bar
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let lane_w = (ev.size.w - gutter_w - 1.0).max(1.0);
                    let frac = f64::from(((ev.at.x - gutter_w - 1.0) / lane_w).clamp(0.0, 1.0));
                    let target = (win_start + frac * eff_span).clamp(0.0, dur);
                    cb_d(s, a, target);
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let step = if ev.mods.shift { 1000.0 } else { 250.0 };
                    let next = match ev.key.as_str() {
                        "ArrowLeft" => (ph - step).clamp(0.0, dur),
                        "ArrowRight" => (ph + step).clamp(0.0, dur),
                        "Home" => 0.0,
                        "End" => dur,
                        _ => return false,
                    };
                    cb_k(s, a, next);
                    true
                });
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
                if block.end_ms <= win_start || block.start_ms >= win_end {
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
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label(format!("Clip {} on {}", block.label, track.label))
                    .selected(is_sel)
                    .w(0.0)
                    .grow(width_f)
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
                        .child(pressable(t, chip, false))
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

        let timeline_body = col()
            .w_full()
            .gap(6.0)
            .child(ruler_bar)
            .child(tracks_col)
            .child(playhead_overlay);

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
// 3. PhotoViewer + PhotoViewerItem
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

/// Fullscreen modal lightbox gallery (`build_overlay`) paired with a clean inline preview card
/// and selectable filmstrip trigger (`build`).
///
/// Supports `Escape` / Close button dismiss, keyboard `ArrowLeft`/`ArrowRight` navigation,
/// zoom `-` / `100%` / `+` controls, live counter (`"2 / 4"`), caption/metadata bar, and
/// clickable bottom thumbnail filmstrip.
pub struct PhotoViewer<S> {
    key: Key,
    items: Vec<PhotoViewerItem>,
    current: usize,
    zoom: f32,
    on_open: Option<Handler<S, usize>>,
    on_select: Option<Handler<S, usize>>,
    on_zoom: Option<Handler<S, f32>>,
    on_close: Option<Action<S>>,
}

impl<S: 'static> PhotoViewer<S> {
    /// Creates a photo viewer for `items` positioned at `current`.
    pub fn new(
        key: impl Into<Key>,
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
                    text("No photos in gallery")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
            );
        }

        let total = self.items.len();
        let cur = self.current.min(total - 1);
        let active = &self.items[cur];

        let mut open_btn = row()
            .key(format!("{k}:open"))
            .role(Role::Button)
            .label(format!("Open {} in lightbox", active.title))
            .h(28.0)
            .pad_xy(10.0, 0.0)
            .gap(6.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .fill(c.accent)
            .hover_fill(c.accent_hover)
            .pressed_fill(held_surface(t, c.accent))
            .pressed_scale(crate::look::PRESS_SCALE)
            .animate(quick(t))
            .child(icon(Builtin::Expand).size(13.0).color(c.on_accent).el())
            .child(
                text("Open lightbox")
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.on_accent),
            );
        if let Some(ref on_open) = self.on_open {
            let f = Rc::clone(on_open);
            open_btn = open_btn.on_press_with(move |s, a| f(s, a, cur));
        }

        let mut strip = row().w_full().gap(8.0);
        for (i, item) in self.items.iter().enumerate() {
            let is_cur = i == cur;
            let mut thumb = col()
                .key(format!("{k}:strip-{i}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Select photo {}", item.title))
                .selected(is_cur)
                .w(0.0)
                .grow(1.0)
                .gap(4.0)
                .pad(4.0)
                .radius(t.radii.medium)
                .fill(if is_cur { selected_fill(t) } else { c.sunken })
                .hover_fill(if is_cur {
                    hover_selected(t)
                } else {
                    hover_surface(t, c.sunken)
                })
                .border(
                    if is_cur { 1.5 } else { 1.0 },
                    if is_cur { c.accent } else { c.line },
                )
                .animate(quick(t))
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
                thumb = thumb.on_press_with(move |s, a| f(s, a, i));
            }
            strip = strip.child(pressable(t, thumb, false));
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
                        .child(pressable(t, open_btn, false)),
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
    pub fn build_overlay(self, cx: &Cx) -> [El<S>; 2] {
        let t = cx.theme();
        let c = &t.colors;
        let (vw, vh) = cx.size();
        let k = self.key.as_str().to_owned();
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
            .unwrap_or_else(|| "Photo viewer".to_string());
        let caption_str = active.and_then(|a| a.caption.clone());
        let meta_str = active.and_then(|a| a.meta.clone());
        let counter = if total == 0 {
            "0 / 0".to_string()
        } else {
            format!("{} / {total}", cur + 1)
        };

        // Top lightbox toolbar: counter, zoom controls, close button
        let mk_zoom_btn = |zid: &str, lbl: &str, txt: &str, target: f32| -> El<S> {
            let mut b = row()
                .key(format!("{k}:{zid}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(lbl)
                .h(26.0)
                .pad_xy(8.0, 0.0)
                .center()
                .radius(t.radii.small)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .border(1.0, c.line)
                .animate(quick(t))
                .child(
                    text(txt)
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            if let Some(ref on_z) = self.on_zoom {
                let f = Rc::clone(on_z);
                b = b.on_press_with(move |s, a| f(s, a, target.clamp(0.5, 2.5)));
            }
            pressable(t, b, false)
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
                "Zoom out",
                "−",
                (zoom - 0.25).max(0.5),
            ))
            .child(mk_zoom_btn(
                "zoom-reset",
                "Reset zoom to 100%",
                &format!("{:.0}%", zoom * 100.0),
                1.0,
            ))
            .child(mk_zoom_btn(
                "zoom-in",
                "Zoom in",
                "+",
                (zoom + 0.25).min(2.5),
            ));

        if let Some(ref on_close) = self.on_close {
            let on_close = Rc::clone(on_close);
            top_bar = top_bar.child(
                IconButton::new(format!("{k}:close"), "Close photo viewer", Builtin::Close)
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| on_close(s, a))
                    .build(cx),
            );
        }

        // Main stage with prev/next buttons and zoomed preview canvas
        let stage_h = 310.0_f32;
        let art_w = (540.0 * zoom).clamp(260.0, 960.0);
        let art_h = (250.0 * zoom).clamp(140.0, 440.0);

        let mut prev_btn = row()
            .key(format!("{k}:prev"))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Previous photo")
            .size(34.0, 34.0)
            .shrink(0.0)
            .center()
            .radius(t.radii.pill)
            .fill(c.raised)
            .hover_fill(hover_surface(t, c.raised))
            .border(1.0, control_border(t))
            .animate(quick(t))
            .child(
                icon(Builtin::ChevronLeft)
                    .size(16.0)
                    .color(c.text_strong)
                    .el(),
            );
        if total > 1
            && let Some(ref on_sel) = self.on_select
        {
            let f = Rc::clone(on_sel);
            let prev_idx = (cur + total - 1) % total;
            prev_btn = prev_btn.on_press_with(move |s, a| f(s, a, prev_idx));
        }

        let mut next_btn = row()
            .key(format!("{k}:next"))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Next photo")
            .size(34.0, 34.0)
            .shrink(0.0)
            .center()
            .radius(t.radii.pill)
            .fill(c.raised)
            .hover_fill(hover_surface(t, c.raised))
            .border(1.0, control_border(t))
            .animate(quick(t))
            .child(
                icon(Builtin::ChevronRight)
                    .size(16.0)
                    .color(c.text_strong)
                    .el(),
            );
        if total > 1
            && let Some(ref on_sel) = self.on_select
        {
            let f = Rc::clone(on_sel);
            let next_idx = (cur + 1) % total;
            next_btn = next_btn.on_press_with(move |s, a| f(s, a, next_idx));
        }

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
            .child(pressable(t, prev_btn, total <= 1))
            .child(canvas_view)
            .child(pressable(t, next_btn, total <= 1));

        // Caption & metadata bar
        let mut meta_bar = row().w_full().align(Align::Center).gap(10.0);
        meta_bar = meta_bar.child(
            text(caption_str.unwrap_or_else(|| {
                "Use Left/Right arrows to browse, Escape to close.".to_string()
            }))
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
        let mut filmstrip = row().w_full().gap(8.0);
        for (i, item) in self.items.iter().enumerate() {
            let is_cur = i == cur;
            let mut thumb = col()
                .key(format!("{k}:thumb-{i}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("View {}", item.title))
                .selected(is_cur)
                .w(0.0)
                .grow(1.0)
                .pad(4.0)
                .gap(3.0)
                .radius(t.radii.small)
                .fill(if is_cur { selected_fill(t) } else { c.sunken })
                .hover_fill(if is_cur {
                    hover_selected(t)
                } else {
                    hover_surface(t, c.sunken)
                })
                .border(
                    if is_cur { 1.5 } else { 1.0 },
                    if is_cur { c.accent } else { c.line },
                )
                .animate(quick(t))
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
                thumb = thumb.on_press_with(move |s, a| f(s, a, i));
            }
            filmstrip = filmstrip.child(pressable(t, thumb, false));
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
// 4. PeerCursor + PeerCursorStage + PeerCursorData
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
        let ink = tone_ink(t, tone);
        let pill_bg = c
            .raised
            .mix(accent, if t.scheme.is_dark() { 0.22 } else { 0.10 });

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

        let mut pill = row()
            .pad_xy(8.0, 3.0)
            .gap(5.0)
            .align(Align::Center)
            .radius(t.radii.pill)
            .fill(pill_bg)
            .hover_fill(hover_surface(t, pill_bg))
            .border(if self.selected { 1.5 } else { 1.0 }, accent)
            .animate(quick(t))
            .child(
                el().size(6.0, 6.0)
                    .radius(t.radii.pill)
                    .fill(accent)
                    .shrink(0.0),
            )
            .child(
                text(self.data.name.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(ink)
                    .shrink(0.0),
            );
        if let Some(status) = self.data.status {
            pill = pill.child(
                text(format!("· {status}"))
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .shrink(0.0),
            );
        }

        let mut wrap = row()
            .key(self.key)
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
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
            let pid = peer.id.clone();
            let accent = tone_color(t, peer.tone);
            let mut chip = row()
                .key(format!("{k}:peer-{pid}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Toggle {} presence", peer.name))
                .checked(peer.active)
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .gap(5.0)
                .align(Align::Center)
                .radius(t.radii.pill)
                .fill(if peer.active {
                    tone_tint(t, peer.tone)
                } else {
                    c.sunken
                })
                .hover_fill(hover(t))
                .border(
                    1.0,
                    if peer.active {
                        accent.with_alpha(0.55)
                    } else {
                        c.line
                    },
                )
                .opacity(if peer.active { 1.0 } else { 0.62 })
                .animate(quick(t))
                .child(
                    el().size(6.0, 6.0)
                        .radius(t.radii.pill)
                        .fill(if peer.active { accent } else { c.text_faint })
                        .shrink(0.0),
                )
                .child(
                    text(peer.name.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if peer.active {
                            tone_ink(t, peer.tone)
                        } else {
                            c.text_muted
                        }),
                );
            if let Some(ref on_toggle) = self.on_toggle {
                let f = Rc::clone(on_toggle);
                chip = chip.on_press_with(move |s, a| f(s, a, pid.clone()));
            }
            presence_bar = presence_bar.child(pressable(t, chip, false));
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
// 5. OgCard + OgData
// ---------------------------------------------------------------------------

/// Metadata payload rendered by an [`OgCard`] OpenGraph link preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OgData {
    /// Hostname / domain label (e.g. `"weft.dev"`).
    pub domain: String,
    /// OpenGraph article or page title.
    pub title: String,
    /// Short 1–2 line OpenGraph description.
    pub description: String,
    /// Optional canonical URL used for accessible labelling.
    pub url: Option<String>,
    /// Optional metadata footer (e.g. `"5 min read · Release 2.4"`).
    pub meta: Option<String>,
    /// Semantic tone tinting the default vector cover banner and favicon badge.
    pub tone: Tone,
    /// Optional vector favicon glyph (default [`Builtin::Globe`]).
    pub icon: Builtin,
}

impl OgData {
    /// Creates an OpenGraph payload with `domain`, `title`, and `description`.
    pub fn new(
        domain: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> OgData {
        OgData {
            domain: domain.into(),
            title: title.into(),
            description: description.into(),
            url: None,
            meta: None,
            tone: Tone::Accent,
            icon: Builtin::Globe,
        }
    }

    /// Sets the target URL string.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Sets optional footer metadata text.
    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// Sets the semantic accent tone for the cover banner and favicon chip.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the vector icon rendered inside the domain favicon badge.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = glyph;
        self
    }
}

/// OpenGraph link-preview card with rich vector or custom cover banner, domain favicon chip,
/// bold title, 2-line description, optional metadata footer, and `.loading(bool)` skeleton mode
/// composing canonical [`Skeleton`].
pub struct OgCard<S> {
    key: Key,
    data: OgData,
    cover: Option<El<S>>,
    cover_height: f32,
    loading: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> OgCard<S> {
    /// Creates an OpenGraph link-preview card from `data`.
    pub fn new(key: impl Into<Key>, data: OgData) -> OgCard<S> {
        OgCard {
            key: key.into(),
            data,
            cover: None,
            cover_height: 112.0,
            loading: false,
            on_press: None,
        }
    }

    /// Supplies a custom cover element instead of the built-in GPU vector cover banner.
    pub fn cover(mut self, el: El<S>) -> Self {
        self.cover = Some(el);
        self
    }

    /// Sets the cover banner height in logical px (default `112.0`).
    pub fn cover_height(mut self, px: f32) -> Self {
        self.cover_height = finite_f32(px, 112.0).clamp(64.0, 240.0);
        self
    }

    /// Renders canonical [`Skeleton`] placeholders while OpenGraph metadata is being fetched.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// Called when the user clicks or activates the link preview card.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the OpenGraph card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        if self.loading {
            return card_frame(
                t,
                CardStyle::Raised,
                col()
                    .key(self.key)
                    .role(Role::ProgressBar)
                    .label(format!("Loading preview for {}", self.data.domain))
                    .busy(true)
                    .w_full()
                    .clip()
                    .child(Skeleton::rect(self.cover_height).radius(0.0).build(cx))
                    .child(
                        col()
                            .w_full()
                            .pad(t.spacing.s3)
                            .gap(8.0)
                            .child(
                                row()
                                    .align(Align::Center)
                                    .gap(6.0)
                                    .child(Skeleton::circle(18.0).build(cx))
                                    .child(Skeleton::rect(11.0).w(92.0).build(cx)),
                            )
                            .child(Skeleton::rect(15.0).w(210.0).build(cx))
                            .child(Skeleton::text(2).build(cx)),
                    ),
            );
        }

        let cover_el = match self.cover {
            Some(custom) => el().w_full().h(self.cover_height).clip().child(custom),
            None => vector_art_banner(
                cx,
                380.0,
                self.cover_height,
                self.data.tone,
                0,
                Some(self.data.icon),
            ),
        };

        let favicon_chip = row()
            .align(Align::Center)
            .gap(6.0)
            .child(
                el().size(18.0, 18.0)
                    .radius(t.radii.small)
                    .fill(tone_tint(t, self.data.tone))
                    .border(1.0, tone_color(t, self.data.tone).with_alpha(0.42))
                    .center()
                    .shrink(0.0)
                    .child(
                        icon(self.data.icon)
                            .size(11.0)
                            .color(tone_ink(t, self.data.tone))
                            .el(),
                    ),
            )
            .child(
                text(self.data.domain.clone())
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .max_lines(1),
            );

        let mut body = col()
            .w_full()
            .pad(t.spacing.s3)
            .gap(6.0)
            .child(favicon_chip)
            .child(
                text(self.data.title.clone())
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .max_lines(2),
            )
            .child(
                text(self.data.description)
                    .font_size(t.text.sm.size)
                    .color(c.text_muted)
                    .max_lines(2),
            );

        if let Some(meta) = self.data.meta {
            body = body.child(
                row()
                    .w_full()
                    .pad_xy(0.0, 2.0)
                    .align(Align::Center)
                    .gap(6.0)
                    .child(
                        text(meta)
                            .grow(1.0)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .max_lines(1),
                    )
                    .child(
                        icon(Builtin::ArrowRight)
                            .size(12.0)
                            .color(c.text_muted)
                            .el()
                            .shrink(0.0),
                    ),
            );
        }

        let accessible_label = match self.data.url {
            Some(url) => format!("{} ({url})", self.data.title),
            None => format!("{} ({})", self.data.title, self.data.domain),
        };

        let mut card = col()
            .key(self.key)
            .role(Role::Button)
            .label(accessible_label)
            .w_full()
            .fill(c.raised)
            .hover_fill(hover_surface(t, c.raised))
            .pressed_fill(held_surface(t, c.raised))
            .border(1.0, c.line)
            .hover_border(c.line_strong)
            .radius(t.radii.large)
            .pressed_scale(crate::look::PRESS_SCALE_CARD)
            .animate(quick(t))
            .clip()
            .child(cover_el)
            .child(body);

        if let Some(cb) = self.on_press {
            card = card.on_press_with(move |s, a| cb(s, a));
        }

        pressable(t, card, false)
    }
}

// ---------------------------------------------------------------------------
// 6. MediaLibrary + MediaAsset + MediaKind + MediaViewMode + filter_media_assets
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
            if name_hit || dim_hit || kind_hit {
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
            let active = self.view_mode == mode;
            let mut b = row()
                .key(format!("{k}:{vid}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(vlabel)
                .checked(active)
                .size(32.0, 32.0)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(if active { c.raised } else { Color::TRANSPARENT })
                .hover_fill(if active {
                    hover_surface(t, c.raised)
                } else {
                    hover(t)
                })
                .border(
                    1.0,
                    if active {
                        c.line_strong
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .animate(quick(t))
                .child(
                    icon(glyph)
                        .size(14.0)
                        .color(if active { c.text_strong } else { c.text_muted })
                        .el(),
                );
            if let Some(ref on_vm) = self.on_view_mode {
                let f = Rc::clone(on_vm);
                b = b.on_press_with(move |s, a| f(s, a, mode));
            }
            pressable(t, b, false)
        };

        let view_toggle = row()
            .pad(2.0)
            .gap(2.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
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
        let mut filter_row = row().w_full().align(Align::Center).gap(6.0);
        let mk_kind_pill = |kid: &str, label: String, target: Option<MediaKind>| -> El<S> {
            let active = self.kind_filter == target;
            let mut pill = row()
                .key(format!("{k}:{kid}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Filter {label}"))
                .checked(active)
                .h(26.0)
                .pad_xy(10.0, 0.0)
                .center()
                .radius(t.radii.pill)
                .fill(if active { c.accent } else { c.sunken })
                .hover_fill(if active {
                    c.accent_hover
                } else {
                    hover_surface(t, c.sunken)
                })
                .border(1.0, if active { c.accent } else { c.line })
                .animate(quick(t))
                .child(
                    text(label)
                        .font_size(t.text.xs.size)
                        .weight(if active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if active { c.on_accent } else { c.text_body }),
                );
            if let Some(ref on_k) = self.on_kind {
                let f = Rc::clone(on_k);
                pill = pill.on_press_with(move |s, a| f(s, a, target));
            }
            pressable(t, pill, false)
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
            let pct = (prog * 100.0).round();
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
                    let cols = 3usize;
                    let mut grid = col().w_full().gap(10.0);
                    for chunk in filtered_indices.chunks(cols) {
                        let mut grid_row = row().w_full().gap(10.0);
                        for &idx in chunk {
                            let asset = &self.assets[idx];
                            let aid = asset.id.clone();
                            let is_sel = self.selected.contains(&aid);
                            let tone = asset.tone.unwrap_or_else(|| asset.kind.tone());

                            let mut card =
                                col()
                                    .key(format!("{k}:asset-{aid}"))
                                    .role(Role::Button)
                                    .pressed_scale(crate::look::PRESS_SCALE)
                                    .label(format!("{} ({})", asset.name, asset.size))
                                    .selected(is_sel)
                                    .w(0.0)
                                    .grow(1.0)
                                    .gap(6.0)
                                    .pad(8.0)
                                    .radius(t.radii.medium)
                                    .fill(if is_sel { selected_fill(t) } else { c.sunken })
                                    .hover_fill(if is_sel {
                                        hover_selected(t)
                                    } else {
                                        hover_surface(t, c.sunken)
                                    })
                                    .border(
                                        if is_sel { 1.5 } else { 1.0 },
                                        if is_sel { c.accent } else { c.line },
                                    )
                                    .animate(quick(t))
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
                                                        if is_sel {
                                                            c.accent
                                                        } else {
                                                            control_border(t)
                                                        },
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
                                                text(asset.dimensions.clone().unwrap_or_else(
                                                    || asset.kind.label().to_string(),
                                                ))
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

                            if let Some(ref on_sel) = self.on_toggle_select {
                                let f = Rc::clone(on_sel);
                                card = card.on_press_with(move |s, a| f(s, a, aid.clone()));
                            }
                            grid_row = grid_row.child(pressable(t, card, false));
                        }
                        for _ in chunk.len()..cols {
                            grid_row = grid_row.child(el().w(0.0).grow(1.0));
                        }
                        grid = grid.child(grid_row);
                    }
                    grid
                }
                MediaViewMode::List => {
                    let mut list = col().w_full().gap(4.0);
                    for &idx in &filtered_indices {
                        let asset = &self.assets[idx];
                        let aid = asset.id.clone();
                        let is_sel = self.selected.contains(&aid);
                        let tone = asset.tone.unwrap_or_else(|| asset.kind.tone());

                        let mut item_row = row()
                            .key(format!("{k}:asset-{aid}"))
                            .role(Role::Button)
                            .pressed_scale(crate::look::PRESS_SCALE)
                            .label(format!("{} ({})", asset.name, asset.size))
                            .selected(is_sel)
                            .w_full()
                            .h(38.0)
                            .pad_xy(10.0, 0.0)
                            .gap(10.0)
                            .align(Align::Center)
                            .radius(t.radii.small)
                            .fill(if is_sel { selected_fill(t) } else { c.sunken })
                            .hover_fill(if is_sel {
                                hover_selected(t)
                            } else {
                                hover_surface(t, c.sunken)
                            })
                            .border(1.0, if is_sel { c.accent } else { c.line })
                            .animate(quick(t))
                            .child(
                                el().size(16.0, 16.0)
                                    .radius(t.radii.small)
                                    .fill(if is_sel { c.accent } else { c.raised })
                                    .border(1.0, if is_sel { c.accent } else { control_border(t) })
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
                            .child(
                                text(asset.name.clone())
                                    .grow(1.0)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong)
                                    .max_lines(1),
                            )
                            .child(
                                Tag::new(asset.kind.label())
                                    .tone(tone)
                                    .size(TagSize::Small)
                                    .build(cx),
                            )
                            .child(
                                text(asset.dimensions.clone().unwrap_or_default())
                                    .font_size(t.text.xs.size)
                                    .family(Family::Mono)
                                    .color(c.text_muted)
                                    .shrink(0.0),
                            )
                            .child(
                                text(asset.size.clone())
                                    .font_size(t.text.xs.size)
                                    .family(Family::Mono)
                                    .color(c.text_muted)
                                    .shrink(0.0),
                            );

                        if let Some(ref on_sel) = self.on_toggle_select {
                            let f = Rc::clone(on_sel);
                            item_row = item_row.on_press_with(move |s, a| f(s, a, aid.clone()));
                        }
                        list = list.child(pressable(t, item_row, false));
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
            footer = footer.child(pressable(
                t,
                row()
                    .key(format!("{k}:clear-sel"))
                    .role(Role::Button)
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .label("Clear selection")
                    .h(24.0)
                    .pad_xy(8.0, 0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(
                        text("Clear")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .on_press_with(move |s, a| on_clear(s, a)),
                false,
            ));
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
    fn snap_canvas_box_aligns_edges_centers_and_computes_gap() {
        let target = CanvasBox::new(40.0, 20.0, 120.0, 60.0);
        // Moving box starts near left edge x=45 (within threshold 8) and 24 px below target bottom (80).
        let moving = CanvasBox::new(45.0, 104.0, 120.0, 60.0);
        let (snapped, guides) = snap_canvas_box(moving, &[target], 8.0);

        assert!((snapped.x - 40.0).abs() < 1e-3);
        assert!((snapped.y - 104.0).abs() < 1e-3);
        assert!(guides.iter().any(|g| g.axis == SnapAxis::Vertical
            && (g.position - 40.0).abs() < 1e-3
            && g.gap_px == Some(24.0)));
        // Center and right edges also align because widths match.
        assert!(
            guides
                .iter()
                .any(|g| g.axis == SnapAxis::Vertical && (g.position - 100.0).abs() < 1e-3)
        );
    }

    #[test]
    fn snap_canvas_box_respects_threshold() {
        let target = CanvasBox::new(40.0, 20.0, 100.0, 60.0);
        // Target X lines: [40, 90, 140]; Moving X lines: [70, 100, 130] (all >= 10 px away).
        let moving = CanvasBox::new(70.0, 120.0, 60.0, 40.0);
        let (snapped, guides) = snap_canvas_box(moving, &[target], 5.0);

        assert_eq!(snapped.x, 70.0);
        assert_eq!(snapped.y, 120.0);
        assert!(guides.is_empty());
    }

    #[test]
    fn snap_canvas_box_guards_nan_and_non_positive_dimensions() {
        let bad_moving = CanvasBox {
            x: f32::NAN,
            y: f32::INFINITY,
            w: -10.0,
            h: 0.0,
            rotation_deg: f32::NAN,
        };
        let target = CanvasBox::new(20.0, 20.0, 100.0, 60.0);
        let (snapped, guides) = snap_canvas_box(bad_moving, &[target], 8.0);
        assert!(snapped.x.is_finite());
        assert!(snapped.y.is_finite());
        assert_eq!(snapped.w, 0.0);
        assert_eq!(snapped.h, 0.0);
        assert_eq!(snapped.rotation_deg, 0.0);
        assert!(guides.is_empty());

        let good = CanvasBox::new(22.0, 20.0, 80.0, 40.0);
        let bad_target = CanvasBox {
            x: 20.0,
            y: 20.0,
            w: f32::NAN,
            h: -5.0,
            rotation_deg: 0.0,
        };
        let (snapped2, guides2) = snap_canvas_box(good, &[bad_target], 8.0);
        assert_eq!(snapped2.x, 22.0);
        assert!(guides2.is_empty());

        let (_, guides_nan_thresh) = snap_canvas_box(good, &[target], f32::NAN);
        assert!(guides_nan_thresh.is_empty());
    }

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
