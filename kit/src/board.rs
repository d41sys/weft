//! A pan-and-zoom canvas, [`Board`], and the pieces it is made of: [`CanvasBox`] frames,
//! [`snap_canvas_box`] alignment with [`SnapGuides`], and the stand-alone [`TransformHandles`]
//! stage.
//!
//! The board draws a dot grid that keeps its density across zoom bands, items the app builds
//! placed at their frames, a marquee that selects what it touches, eight resize handles on the
//! one item chosen, and alignment guides while items move. Everything it changes lives in the
//! [`BoardModel`] the app keeps; the pure parts ([`items_in_rect`], [`resize_box`],
//! [`grid_step`], [`bounds_of`]) are public and tested.
//!
//! Items with ports are joined by wires ([`BoardWire`]): pulled from one port to another, chosen,
//! bent and removed on the board.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, Color, ColorExt, Cursor, Cx, DragEvent, DragPhase, El, Family,
    Justify, Key, KeyEvent, MenuAt, Path, Point, Popup, Rect, Role, Size, col, el, memo, path, row,
    text,
};

use crate::breakpoint::{is_narrow, row_or_wrap};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::context_menu::{ContextMenuModel, MenuOption, menu_at};
use crate::look::{Action, Handler, Press, Pressing, hover_surface, pressable, quick, tone_color};
use crate::tag::{Tag, TagSize};
use crate::zoom_pan::ZoomPanModel;

mod wires;

pub use wires::{
    BoardPort, BoardWire, JoinRule, PortFlow, PortSide, WireEnd, WireLook, distance_to_line,
    route_wire,
};
use wires::{Hover, Pull};

/// Sanitizes an `f32`, replacing `NaN` or infinite values with `fallback`.
#[inline]
pub(crate) fn finite_f32(v: f32, fallback: f32) -> f32 {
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
                            .max_lines(1)
                            .tooltip_when_cut(),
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
                .press(t, Press::Standard)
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
                .press(t, Press::Standard)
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
            Tag::new(hud_label)
                .tone(Tone::Accent)
                .build(cx)
                .key(format!("{k}:hud"))
                .absolute()
                .left(hud_x)
                .top(hud_y)
                .a11y_hidden(true),
        );

        // Footer control strip: deterministic nudge, rotate, and snap readout
        let mk_ctrl = |cid: &str, clabel: &str, glyph: Builtin, delta: (f32, f32, f32)| -> El<S> {
            let mut b = IconButton::new(format!("{k}:{cid}"), clabel, glyph)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Compact);
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                let targets = target_boxes.clone();
                b = b.on_press(move |s, a| {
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
            b.build(cx)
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

        let controls = row_or_wrap(is_narrow(cx))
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
                    row_or_wrap(is_narrow(cx))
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
// Board
// ---------------------------------------------------------------------------

/// The spacing of the board's grid in world px at zoom 1.
const GRID: f32 = 24.0;
/// The least an item may be, in world px.
const MIN_SIDE: f32 = 16.0;

/// What a drag on the empty board does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoardTool {
    /// Draws a marquee that selects the items it touches.
    #[default]
    Select,
    /// Moves the view.
    Hand,
}

/// One of the eight handles on the chosen item's frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResizeHandle {
    /// Top left corner.
    NorthWest,
    /// Top edge.
    North,
    /// Top right corner.
    NorthEast,
    /// Right edge.
    East,
    /// Bottom right corner.
    SouthEast,
    /// Bottom edge.
    South,
    /// Bottom left corner.
    SouthWest,
    /// Left edge.
    West,
}

impl ResizeHandle {
    /// All eight, clockwise from the top left.
    pub const ALL: [ResizeHandle; 8] = [
        ResizeHandle::NorthWest,
        ResizeHandle::North,
        ResizeHandle::NorthEast,
        ResizeHandle::East,
        ResizeHandle::SouthEast,
        ResizeHandle::South,
        ResizeHandle::SouthWest,
        ResizeHandle::West,
    ];

    /// Which edges it moves: (left, top, right, bottom).
    fn edges(self) -> (bool, bool, bool, bool) {
        use ResizeHandle::*;
        match self {
            NorthWest => (true, true, false, false),
            North => (false, true, false, false),
            NorthEast => (false, true, true, false),
            East => (false, false, true, false),
            SouthEast => (false, false, true, true),
            South => (false, false, false, true),
            SouthWest => (true, false, false, true),
            West => (true, false, false, false),
        }
    }

    /// Where it sits on `b`, as fractions of its width and height.
    fn anchor(self) -> (f32, f32) {
        let (l, t, r, bo) = self.edges();
        let fx = if l {
            0.0
        } else if r {
            1.0
        } else {
            0.5
        };
        let fy = if t {
            0.0
        } else if bo {
            1.0
        } else {
            0.5
        };
        (fx, fy)
    }

    fn id(self) -> &'static str {
        use ResizeHandle::*;
        match self {
            NorthWest => "nw",
            North => "n",
            NorthEast => "ne",
            East => "e",
            SouthEast => "se",
            South => "s",
            SouthWest => "sw",
            West => "w",
        }
    }

    fn cursor(self) -> Cursor {
        use ResizeHandle::*;
        match self {
            North | South => Cursor::ResizeY,
            East | West => Cursor::ResizeX,
            NorthWest | SouthEast | NorthEast | SouthWest => Cursor::Crosshair,
        }
    }
}

/// `b` with the edges `handle` holds moved by `(dx, dy)` world px; an edge pulled past the one
/// across from it stops `MIN_SIDE` short of it.
pub fn resize_box(b: CanvasBox, handle: ResizeHandle, dx: f32, dy: f32) -> CanvasBox {
    let (l, t, r, bo) = handle.edges();
    let (dx, dy) = (finite_f32(dx, 0.0), finite_f32(dy, 0.0));
    let (mut x0, mut y0, mut x1, mut y1) = (b.x, b.y, b.right(), b.bottom());
    if l {
        x0 = (x0 + dx).min(x1 - MIN_SIDE);
    }
    if r {
        x1 = (x1 + dx).max(x0 + MIN_SIDE);
    }
    if t {
        y0 = (y0 + dy).min(y1 - MIN_SIDE);
    }
    if bo {
        y1 = (y1 + dy).max(y0 + MIN_SIDE);
    }
    CanvasBox {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
        rotation_deg: b.rotation_deg,
    }
}

/// The smallest box around `boxes`, or `None` for none.
pub fn bounds_of(boxes: impl IntoIterator<Item = CanvasBox>) -> Option<CanvasBox> {
    let mut it = boxes.into_iter();
    let first = it.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.right(), first.bottom());
    for b in it {
        x0 = x0.min(b.x);
        y0 = y0.min(b.y);
        x1 = x1.max(b.right());
        y1 = y1.max(b.bottom());
    }
    Some(CanvasBox {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
        rotation_deg: 0.0,
    })
}

/// The ids of the items whose frames meet `r` (world px), in their order.
pub fn items_in_rect(items: &[BoardItem], r: Rect) -> Vec<String> {
    items
        .iter()
        .filter(|i| {
            let f = i.frame;
            f.x < r.x + r.w && f.right() > r.x && f.y < r.y + r.h && f.bottom() > r.y
        })
        .map(|i| i.id.clone())
        .collect()
}

/// The grid spacing in screen px at `zoom`: `base * zoom`, doubled or halved by whole bands so
/// that it stays between `base / 2` and `base * 2` and the dots neither crowd nor thin out.
pub fn grid_step(base: f32, zoom: f32) -> f32 {
    let base = base.max(1.0);
    let mut step = base * finite_f32(zoom, 1.0).max(1e-3);
    while step < base * 0.5 {
        step *= 2.0;
    }
    while step > base * 2.0 {
        step *= 0.5;
    }
    step
}

/// One thing on a [`Board`]: an id and where it is in world px. What it shows is the app's
/// ([`Board::item_view`]).
#[derive(Clone, Debug, PartialEq)]
pub struct BoardItem {
    /// Stable id, unique on the board.
    pub id: String,
    /// What tools call it.
    pub label: String,
    /// Where it is and how large, in world px.
    pub frame: CanvasBox,
    /// The places on its edges that wires go to.
    pub ports: Vec<BoardPort>,
    /// Whether its handles change its width, and its height.
    pub resizes: (bool, bool),
}

impl BoardItem {
    /// An item at `frame`, with no ports.
    pub fn new(id: impl Into<String>, label: impl Into<String>, frame: CanvasBox) -> BoardItem {
        BoardItem {
            id: id.into(),
            label: label.into(),
            frame,
            ports: Vec::new(),
            resizes: (true, true),
        }
    }

    /// Gives it ports.
    pub fn ports(mut self, ports: impl IntoIterator<Item = BoardPort>) -> Self {
        self.ports = ports.into_iter().collect();
        self
    }

    /// Says whether its handles change its width, and its height.
    pub fn resizes(mut self, width: bool, height: bool) -> Self {
        self.resizes = (width, height);
        self
    }

    /// Whether `handle` is shown on it at `zoom`: it changes a side that may change, and is not
    /// where a port is.
    fn has_handle(&self, handle: ResizeHandle, zoom: f32) -> bool {
        let (l, t, r, b) = handle.edges();
        if (l || r) && !self.resizes.0 || (t || b) && !self.resizes.1 {
            return false;
        }
        let side = match (l, t, r, b) {
            (true, false, false, false) => PortSide::Left,
            (false, true, false, false) => PortSide::Top,
            (false, false, true, false) => PortSide::Right,
            (false, false, false, true) => PortSide::Bottom,
            _ => return true,
        };
        let long = match side {
            PortSide::Left | PortSide::Right => self.frame.h,
            PortSide::Top | PortSide::Bottom => self.frame.w,
        };
        !self
            .ports
            .iter()
            .any(|p| p.side == side && (p.at - 0.5).abs() * long * zoom < 12.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Gesture {
    /// Corners in world px.
    Marquee(Point, Point),
    /// The items moving and where each started. Held by id, as the app may change the items
    /// under a drag.
    Move(HashMap<String, CanvasBox>),
    Resize(String, ResizeHandle, CanvasBox),
    /// A wire is being pulled out of a port.
    Pull(Pull),
    /// A bend of the chosen wire, which the first move makes when `makes`.
    Bend {
        bend: usize,
        makes: bool,
    },
    /// A press chose a wire: the rest of the drag does nothing.
    Held,
}

/// What an undo brings back.
#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    items: Vec<BoardItem>,
    wires: Vec<BoardWire>,
}

/// What a [`Board`] keeps: the view, the items, which are chosen, the tool, and a gesture in
/// progress. Keep one in the state and give the board a function to it.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardModel {
    /// Pan and zoom; the content is scaled about the board's centre.
    pub view: ZoomPanModel,
    /// What is on the board, back to front.
    pub items: Vec<BoardItem>,
    /// The ids of the chosen items.
    pub selection: Vec<String>,
    /// The lines between the items' ports.
    pub wires: Vec<BoardWire>,
    /// The id of the chosen wire; no item is chosen with it.
    pub wire: Option<String>,
    /// How a wire the person pulls is drawn.
    pub new_wires: WireLook,
    /// Whether two ports whose flows fit may be joined. Unless set: when they are of different
    /// items and not joined yet.
    pub may_join: JoinRule,
    /// What a drag on the empty board does.
    pub tool: BoardTool,
    /// How near, in screen px, a moving item's edge or centre snaps to another's (0: never).
    pub snap: f32,
    gesture: Option<Gesture>,
    hover: Option<Hover>,
    guides: Vec<SnapGuide>,
    /// The choice before the last drag on an item began, and whether that drag moved: a press
    /// that ends a drag that did not move is a click.
    before: Vec<String>,
    moved: bool,
    /// A zoom on its way: to `zoom` about a screen point, or to a whole view.
    glide: Option<BoardGlide>,
    /// The last edit was a nudge of the same choice: the next one is undone with it.
    nudging: bool,
    /// Undo/redo snapshots (capped to 64 entries).
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum BoardGlide {
    /// Zooms to `zoom` keeping what is under `at` on a board of `size` there.
    About { zoom: f32, at: Point, size: Size },
    /// Goes to this zoom and pan.
    To { zoom: f32, pan_x: f32, pan_y: f32 },
}

/// How fast a glide closes on its zoom, a second (exponential).
const GLIDE_RATE: f32 = 16.0;

impl Default for BoardModel {
    fn default() -> Self {
        BoardModel::new(Vec::new())
    }
}

/// Where the world is on the screen as it is drawn.
#[derive(Clone, Copy)]
struct Eye {
    zoom: f32,
    /// The world's origin, in screen px.
    x: f32,
    y: f32,
    size: Size,
    /// How many pixels a px is, while the board goes by whole ones.
    pixels: Option<f32>,
}

impl Eye {
    /// The eye of `m` on a board of `size`, on a screen of `scale` pixels to a px. A board that
    /// is only moved goes by whole pixels: every item keeps its place among the pixels, so the
    /// pictures made of it are used again and its lines stay as sharp as they were.
    fn new(m: &BoardModel, size: Size, scale: f32) -> Eye {
        let at = m.to_screen(Point::new(0.0, 0.0), size);
        let mut eye = Eye {
            zoom: m.view.zoom,
            x: at.x,
            y: at.y,
            size,
            // A zoom that glides goes by less than a pixel, or it would shake.
            pixels: (!m.moving()).then_some(scale),
        };
        (eye.x, eye.y) = (eye.whole(at.x), eye.whole(at.y));
        eye
    }

    fn whole(&self, v: f32) -> f32 {
        self.pixels.map_or(v, |scale| (v * scale).round() / scale)
    }

    fn at(&self, p: Point) -> Point {
        Point::new(self.x + self.zoom * p.x, self.y + self.zoom * p.y)
    }
}

impl BoardModel {
    /// A board of `items` at zoom 1, snapping within 6 px.
    pub fn new(items: Vec<BoardItem>) -> BoardModel {
        let mut view = ZoomPanModel::new();
        view.min_zoom = 0.1;
        view.max_zoom = 8.0;
        BoardModel {
            view,
            items,
            selection: Vec::new(),
            wires: Vec::new(),
            wire: None,
            new_wires: WireLook::default(),
            may_join: JoinRule::default(),
            tool: BoardTool::Select,
            snap: 6.0,
            gesture: None,
            hover: None,
            guides: Vec::new(),
            before: Vec::new(),
            moved: false,
            glide: None,
            nudging: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    /// Saves the items and wires as they are, for [`BoardModel::undo`] to bring back. What a
    /// person does on the board saves itself; call it before an edit of the app's own.
    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= 64 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(Snapshot {
            items: self.items.clone(),
            wires: self.wires.clone(),
        });
        self.redo_stack.clear();
        self.nudging = false;
    }

    /// Puts `to` on the board and returns what was there.
    fn swap(&mut self, to: Snapshot) -> Snapshot {
        let was = Snapshot {
            items: std::mem::replace(&mut self.items, to.items),
            wires: std::mem::replace(&mut self.wires, to.wires),
        };
        self.selection
            .retain(|id| self.items.iter().any(|i| &i.id == id));
        if self.chosen_wire().is_none() {
            self.wire = None;
        }
        self.gesture = None;
        self.nudging = false;
        was
    }

    /// Takes back the last edit. Returns `true` when there was one.
    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let was = self.swap(prev);
        self.redo_stack.push(was);
        true
    }

    /// Does the last undone edit again. Returns `true` when there was one.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let was = self.swap(next);
        self.undo_stack.push(was);
        true
    }

    /// Selects every item on the board. Returns `true` if the selection changed.
    pub fn select_all(&mut self) -> bool {
        let all: Vec<String> = self.items.iter().map(|i| i.id.clone()).collect();
        if self.selection == all {
            return false;
        }
        self.wire = None;
        self.selection = all;
        true
    }

    /// Duplicates all selected items offset by `(24, 24)` world px and selects the copies.
    pub fn duplicate_selected(&mut self) -> bool {
        if self.selection.is_empty() {
            return false;
        }
        self.push_undo();
        let mut added = Vec::new();
        let mut next_idx = self.items.len() + 1;
        let selected: Vec<BoardItem> = self
            .items
            .iter()
            .filter(|i| self.selection.contains(&i.id))
            .cloned()
            .collect();
        for mut copy in selected {
            loop {
                let candidate = format!("{}-copy-{next_idx}", copy.id);
                next_idx += 1;
                if !self.items.iter().any(|i| i.id == candidate) {
                    copy.id = candidate;
                    break;
                }
            }
            copy.frame.x += 24.0;
            copy.frame.y += 24.0;
            added.push(copy.id.clone());
            self.items.push(copy);
        }
        self.selection = added;
        true
    }

    /// Glides pan and zoom to frame all items (or the current selection when `selection_only` is
    /// true) cleanly inside `size`.
    pub fn zoom_to_fit(&mut self, size: Size, selection_only: bool) {
        let iter = self
            .items
            .iter()
            .filter(|i| !selection_only || self.selection.contains(&i.id))
            .map(|i| i.frame);
        let Some(bounds) = bounds_of(iter) else {
            self.glide_home();
            return;
        };
        let pad = 40.0;
        let avail_w = (size.w - pad * 2.0).max(40.0);
        let avail_h = (size.h - pad * 2.0).max(40.0);
        let zoom = (avail_w / bounds.w.max(1.0))
            .min(avail_h / bounds.h.max(1.0))
            .clamp(self.view.min_zoom, self.view.max_zoom);
        let pan_x = -zoom * (bounds.cx() - size.w * 0.5);
        let pan_y = -zoom * (bounds.cy() - size.h * 0.5);
        self.glide = Some(BoardGlide::To { zoom, pan_x, pan_y });
    }

    /// Zooms by `factor` about `at` on a board of `size` as [`ZoomPanModel::zoom_at`] does,
    /// over a few frames ([`BoardModel::step`] moves it). Zooms that come before it ends add up.
    pub fn glide_zoom(&mut self, factor: f32, at: Point, size: Size) {
        let from = match self.glide {
            Some(BoardGlide::About { zoom, .. }) => zoom,
            _ => self.view.zoom,
        };
        let zoom = (from * finite_f32(factor, 1.0)).clamp(self.view.min_zoom, self.view.max_zoom);
        self.glide = (zoom != self.view.zoom).then_some(BoardGlide::About { zoom, at, size });
    }

    /// Glides back to zoom 1, unpanned.
    pub fn glide_home(&mut self) {
        self.glide = Some(BoardGlide::To {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        });
    }

    /// Whether a zoom glides: [`BoardModel::step`] is due.
    pub fn moving(&self) -> bool {
        self.glide.is_some()
    }

    /// Moves a glide on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        let k = 1.0 - (-dt * GLIDE_RATE).exp();
        self.glide = match self.glide {
            None => None,
            Some(BoardGlide::About { zoom, at, size }) => {
                // Steps in the ratio, so equal times zoom by equal factors.
                let left = (zoom / self.view.zoom).ln();
                let last = left.abs() < 0.002;
                self.view
                    .zoom_at((if last { left } else { left * k }).exp(), at, size);
                (!last).then_some(BoardGlide::About { zoom, at, size })
            }
            Some(g @ BoardGlide::To { zoom, pan_x, pan_y }) => {
                let v = &mut self.view;
                let last = (zoom / v.zoom).ln().abs() < 0.002
                    && (pan_x - v.pan_x).abs() < 0.5
                    && (pan_y - v.pan_y).abs() < 0.5;
                let k = if last { 1.0 } else { k };
                v.zoom *= ((zoom / v.zoom).ln() * k).exp();
                v.pan_x += (pan_x - v.pan_x) * k;
                v.pan_y += (pan_y - v.pan_y) * k;
                (!last).then_some(g)
            }
        };
    }

    /// Where world point `p` is on a board of `size`.
    pub fn to_screen(&self, p: Point, size: Size) -> Point {
        let (cx, cy) = (size.w * 0.5, size.h * 0.5);
        let z = self.view.zoom;
        Point::new(
            cx + self.view.pan_x + z * (p.x - cx),
            cy + self.view.pan_y + z * (p.y - cy),
        )
    }

    /// The world point under screen point `p` on a board of `size`.
    pub fn to_world(&self, p: Point, size: Size) -> Point {
        let (cx, cy) = (size.w * 0.5, size.h * 0.5);
        let z = self.view.zoom;
        Point::new(
            cx + (p.x - cx - self.view.pan_x) / z,
            cy + (p.y - cy - self.view.pan_y) / z,
        )
    }

    /// Whether the item `id` is chosen.
    pub fn is_selected(&self, id: &str) -> bool {
        self.selection.iter().any(|s| s == id)
    }

    /// Chooses `id`; with `add`, toggles it in the choice instead of choosing it alone.
    pub fn select(&mut self, id: &str, add: bool) {
        self.wire = None;
        self.nudging = false;
        if add {
            if let Some(i) = self.selection.iter().position(|s| s == id) {
                self.selection.remove(i);
            } else {
                self.selection.push(id.to_string());
            }
        } else {
            self.selection = vec![id.to_string()];
        }
    }

    /// Moves the chosen items by `(dx, dy)` world px. Nudges in a row are undone together.
    pub fn nudge(&mut self, dx: f32, dy: f32) {
        if !self.nudging && !self.selection.is_empty() {
            self.push_undo();
            self.nudging = true;
        }
        for it in &mut self.items {
            if self.selection.contains(&it.id) {
                it.frame.x += dx;
                it.frame.y += dy;
            }
        }
    }

    /// Removes the chosen items with the wires at them, or the chosen wire, and returns the ids
    /// of what was chosen.
    pub fn delete_selection(&mut self) -> Vec<String> {
        if self.selection.is_empty() && self.wire.is_none() {
            return Vec::new();
        }
        self.push_undo();
        self.hover = None;
        let mut gone = std::mem::take(&mut self.selection);
        self.items.retain(|i| !gone.contains(&i.id));
        self.wires
            .retain(|w| !gone.contains(&w.from.item) && !gone.contains(&w.to.item));
        if let Some(id) = self.wire.take() {
            self.wires.retain(|w| w.id != id);
            gone.push(id);
        }
        gone
    }

    /// The marquee in progress, in world px.
    pub fn marquee(&self) -> Option<Rect> {
        match self.gesture {
            Some(Gesture::Marquee(a, b)) => Some(Rect::new(
                a.x.min(b.x),
                a.y.min(b.y),
                (a.x - b.x).abs(),
                (a.y - b.y).abs(),
            )),
            _ => None,
        }
    }

    /// The alignment guides of a move in progress, in world px.
    pub fn guides(&self) -> &[SnapGuide] {
        &self.guides
    }

    /// A step of a drag, at world point `at`, that is on a port, a wire or a bend and not on what
    /// is under it; `None` when it is not, else whether it ended.
    fn drag_wiring(&mut self, phase: DragPhase, at: Point, lines: bool) -> Option<bool> {
        match phase {
            DragPhase::Start => self.grab_wiring(at, lines).then_some(false),
            DragPhase::Move => self.move_wiring(at).then_some(false),
            DragPhase::End => self.drop_wiring().then_some(true),
        }
    }

    /// A drag on the board where no item is: it pulls a wire out of a port, bends the chosen
    /// wire or chooses one, and else draws a marquee, or pans with the hand tool. Returns true
    /// when it ended.
    pub fn drag_board(&mut self, ev: DragEvent) -> bool {
        self.glide = None;
        let at = self.to_world(ev.at, ev.size);
        if let Some(ended) = self.drag_wiring(ev.phase, at, true) {
            return ended;
        }
        if self.tool == BoardTool::Hand {
            self.view.handle_drag(ev);
            return ev.phase == DragPhase::End;
        }
        match ev.phase {
            DragPhase::Start => {
                self.wire = None;
                self.selection.clear();
                self.gesture = Some(Gesture::Marquee(at, at));
            }
            DragPhase::Move => {
                if let Some(Gesture::Marquee(from, _)) = self.gesture {
                    self.gesture = Some(Gesture::Marquee(from, at));
                    if let Some(r) = self.marquee() {
                        self.selection = items_in_rect(&self.items, r);
                    }
                }
            }
            DragPhase::End => {
                if let Some(r) = self.marquee() {
                    self.selection = items_in_rect(&self.items, r);
                }
                self.gesture = None;
                return true;
            }
        }
        false
    }

    /// A drag on item `id`: on a port it pulls a wire out of it. Else the item is chosen (alone,
    /// unless it already was), and the choice moves, snapping to the other items. Returns true
    /// when it ended.
    pub fn drag_item(&mut self, id: &str, ev: DragEvent) -> bool {
        let z = self.view.zoom.max(1e-3);
        if let Some(f) = self.items.iter().find(|i| i.id == id).map(|i| i.frame) {
            // The box the event is in is the item's on the screen, about the same centre.
            let at = Point::new(
                f.cx() + (ev.at.x - ev.size.w * 0.5) / z,
                f.cy() + (ev.at.y - ev.size.h * 0.5) / z,
            );
            if let Some(ended) = self.drag_wiring(ev.phase, at, false) {
                return ended;
            }
        }
        match ev.phase {
            DragPhase::Start => {
                self.before = self.selection.clone();
                self.moved = false;
                if !self.is_selected(id) {
                    self.select(id, false);
                }
                let start = self
                    .items
                    .iter()
                    .filter(|it| self.selection.contains(&it.id))
                    .map(|it| (it.id.clone(), it.frame))
                    .collect();
                self.gesture = Some(Gesture::Move(start));
            }
            DragPhase::Move => {
                if !matches!(self.gesture, Some(Gesture::Move(_))) {
                    return false;
                }
                if !self.moved && (ev.dx != 0.0 || ev.dy != 0.0) {
                    self.moved = true;
                    self.push_undo();
                }
                let Some(Gesture::Move(start)) = &self.gesture else {
                    return false;
                };
                let (mut dx, mut dy) = (ev.dx / z, ev.dy / z);
                self.guides.clear();
                if self.snap > 0.0
                    && let Some(b) = bounds_of(
                        self.items
                            .iter()
                            .filter_map(|it| start.get(&it.id).copied()),
                    )
                {
                    let moving = CanvasBox {
                        x: b.x + dx,
                        y: b.y + dy,
                        ..b
                    };
                    let others: Vec<CanvasBox> = self
                        .items
                        .iter()
                        .filter(|it| !start.contains_key(&it.id))
                        .map(|it| it.frame)
                        .collect();
                    let (snapped, guides) = snap_canvas_box(moving, &others, self.snap / z);
                    dx += snapped.x - moving.x;
                    dy += snapped.y - moving.y;
                    self.guides = guides;
                }
                for it in &mut self.items {
                    if let Some(f) = start.get(&it.id) {
                        it.frame.x = f.x + dx;
                        it.frame.y = f.y + dy;
                    }
                }
            }
            DragPhase::End => {
                self.gesture = None;
                self.guides.clear();
                return true;
            }
        }
        false
    }

    /// A press on item `id`, after the drag it began: with `add` (Shift) a click toggles the
    /// item in the choice there was before. Returns true when the choice changed.
    pub fn click_item(&mut self, id: &str, add: bool) -> bool {
        if self.moved || !add {
            return false;
        }
        self.selection = std::mem::take(&mut self.before);
        self.select(id, true);
        true
    }

    /// A drag on a resize handle of item `index`. Returns true when it ended.
    fn drag_handle(&mut self, index: usize, handle: ResizeHandle, ev: DragEvent) -> bool {
        let z = self.view.zoom.max(1e-3);
        match ev.phase {
            DragPhase::Start => {
                if let Some(it) = self.items.get(index) {
                    self.moved = false;
                    self.gesture = Some(Gesture::Resize(it.id.clone(), handle, it.frame));
                }
            }
            DragPhase::Move => {
                if !self.moved && (ev.dx != 0.0 || ev.dy != 0.0) {
                    self.moved = true;
                    self.push_undo();
                }
                if let Some(Gesture::Resize(id, h, start)) = &self.gesture
                    && let Some(it) = self.items.iter_mut().find(|it| it.id == *id)
                {
                    it.frame = resize_box(*start, *h, ev.dx / z, ev.dy / z);
                }
            }
            DragPhase::End => {
                self.gesture = None;
                return true;
            }
        }
        false
    }
}

/// The menu of a [`Board`]: where it is open, where that is kept, and its items.
struct BoardMenu<S> {
    at: Option<Point>,
    get: fn(&mut S) -> &mut ContextMenuModel,
    items: Vec<MenuOption<S>>,
}

type ItemView<'a, S> = Box<dyn Fn(&BoardItem, bool) -> El<S> + 'a>;

/// A canvas to pan and zoom with items on it to choose, move and resize.
///
/// A drag on the empty board draws a marquee (or pans, with [`BoardTool::Hand`]); a drag on an
/// item moves the chosen items, which snap to the others' edges and centres and show guides;
/// Shift and a press add an item to the choice or take it out. The one chosen item has eight
/// handles, keyed `{key}:handle:{nw|n|ne|e|se|s|sw|w}`. The wheel pans and, with Cmd or Ctrl,
/// zooms about the pointer. With the focus on the board, the arrows nudge the choice (Shift for
/// ten), Delete and Backspace remove it, Escape clears it, `+`, `-` and `0` zoom, and `h` and
/// `v` pick the hand and the select tool. Items are keyed `{key}:item:{id}`.
///
/// Under the pointer an item shows its ports, keyed `{key}:port:{item}:{port}`; a drag from one
/// pulls a wire, which jumps to a port it may go to. A press on a wire, keyed `{key}:wire:{id}`,
/// chooses it. Dragging the dot half way along it, `{key}:bend-new:{n}`, bends it there; a bend,
/// `{key}:bend:{n}`, put back in line is taken out. Delete removes the chosen wire.
pub struct Board<'a, S> {
    key: Key,
    label: String,
    model: &'a BoardModel,
    get: fn(&mut S) -> &mut BoardModel,
    size: Size,
    outlines: bool,
    item_view: Option<ItemView<'a, S>>,
    on_change: Option<Action<S>>,
    tool_labels: Option<(String, String)>,
    minimap: Option<String>,
    menu: Option<BoardMenu<S>>,
}

impl<'a, S: 'static> Board<'a, S> {
    /// A board named `label` for tools, showing `model`, which `get` finds in the state.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &'a BoardModel,
        get: fn(&mut S) -> &mut BoardModel,
    ) -> Board<'a, S> {
        Board {
            key: key.into(),
            label: label.into(),
            model,
            get,
            size: Size::new(640.0, 400.0),
            outlines: true,
            item_view: None,
            on_change: None,
            tool_labels: None,
            minimap: None,
            menu: None,
        }
    }

    /// Shows an overview named `label` in the lower end corner: every item, and the part of
    /// the board in view; pressing or dragging in it brings that place to the middle.
    pub fn minimap(mut self, label: impl Into<String>) -> Self {
        self.minimap = Some(label.into());
        self
    }

    /// The size of the board in px (`640 x 400` unless set).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(
            finite_f32(width, 640.0).max(64.0),
            finite_f32(height, 400.0).max(64.0),
        );
        self
    }

    /// What each item shows, given whether it is chosen; it is laid out at the item's world
    /// size and scaled with the board. Without it an item is a plain card with its label.
    pub fn item_view(mut self, f: impl Fn(&BoardItem, bool) -> El<S> + 'a) -> Self {
        self.item_view = Some(Box::new(f));
        self
    }

    /// Whether a chosen item gets a line round it, which it does unless this says no: for an
    /// [`item_view`](Board::item_view) that shows the choice itself.
    pub fn outlines(mut self, on: bool) -> Self {
        self.outlines = on;
        self
    }

    /// A menu for the wire or the items that are chosen, `items`, open where `model` says. A
    /// secondary click chooses what is under it first, so make the items from the choice; on the
    /// empty board it opens none. The menu key opens it for the choice there is.
    pub fn context_menu(
        mut self,
        model: &ContextMenuModel,
        get: fn(&mut S) -> &mut ContextMenuModel,
        items: Vec<MenuOption<S>>,
    ) -> Self {
        self.menu = Some(BoardMenu {
            at: model.at(),
            get,
            items,
        });
        self
    }

    /// Runs when a move, a resize, a marquee or a key changed the items or the choice.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Shows a tool switch with these names for the select and the hand tool.
    pub fn tools(mut self, select: impl Into<String>, hand: impl Into<String>) -> Self {
        self.tool_labels = Some((select.into(), hand.into()));
        self
    }

    /// Builds the board.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let get = self.get;
        let size = self.size;
        let m = self.model;
        let z = m.view.zoom;
        let eye = Eye::new(m, size, cx.scale());
        let wired = !m.wires.is_empty() || m.items.iter().any(|i| !i.ports.is_empty());
        let changed = self.on_change.clone();
        let tell = move |s: &mut S, a: &mut Act| {
            if let Some(f) = &changed {
                f(s, a);
            }
        };
        let tell = Rc::new(tell);

        // The dot grid: its spacing kept within a band as the zoom changes. Within a band the
        // dots between the coarse ones fade in as the zoom grows, until they are the coarse
        // ones of the next band, so no zoom makes the grid jump; the dots grow a little too.
        let step = grid_step(GRID, z);
        let coarse = if step < GRID { step * 2.0 } else { step };
        let fine = coarse * 0.5;
        let between = (coarse / GRID - 1.0).clamp(0.0, 1.0);
        // The dots are one drawing, a step larger than the board, which is moved under it.
        let (ox, oy) = (
            eye.whole(eye.x.rem_euclid(coarse)) - coarse,
            eye.whole(eye.y.rem_euclid(coarse)) - coarse,
        );
        let sheet = Size::new(size.w + coarse * 2.0, size.h + coarse * 2.0);
        let r = (0.75 * z.max(1e-3).powf(0.2)).clamp(0.55, 1.1);
        let dot_ink = if t.scheme.is_dark() {
            c.text_faint.with_alpha(0.5)
        } else {
            c.text_faint.with_alpha(0.45)
        };
        let grid_ver = {
            let mut hs = DefaultHasher::new();
            (
                size.w.to_bits(),
                size.h.to_bits(),
                fine.to_bits(),
                r.to_bits(),
                between.to_bits(),
                [dot_ink.r, dot_ink.g, dot_ink.b, dot_ink.a].map(f32::to_bits),
            )
                .hash(&mut hs);
            hs.finish()
        };
        let grid_layer = memo(format!("{k}:grid"), grid_ver, move || {
            // A row of dots is a drawing a few pixels high that every row like it shares: one
            // of the whole grid would be drawn again, as large as the board, at each zoom.
            let row = |from: f32, by: f32| {
                let mut dots = Path::new();
                let mut x = from + r;
                while x < sheet.w {
                    dots.move_to(Point::new(x - r, 0.0))
                        .line_to(Point::new(x + r, 0.0))
                        .line_to(Point::new(x + r, r * 2.0))
                        .line_to(Point::new(x - r, r * 2.0))
                        .close();
                    x += by;
                }
                dots
            };
            let faint = (between > 0.02).then(|| dot_ink.with_alpha(dot_ink.a * between));
            let (main, halves, all) = (row(0.0, coarse), row(fine, coarse), row(0.0, fine));
            let place = |p: &Path, y: f32, ink: Color| {
                path(p.clone())
                    .view_box(Rect::new(0.0, 0.0, sheet.w, r * 2.0))
                    .absolute()
                    .left(-r)
                    .top(y - r)
                    .size(sheet.w, r * 2.0)
                    .path_fill(ink)
            };
            let mut rows = Vec::new();
            for j in 0..(sheet.h / coarse).ceil() as u32 {
                let y = j as f32 * coarse;
                rows.push(place(&main, y, dot_ink));
                if let Some(faint) = faint {
                    rows.push(place(&halves, y, faint));
                    rows.push(place(&all, y + fine, faint));
                }
            }
            el().absolute()
                .left(0.0)
                .top(0.0)
                .size(sheet.w, sheet.h)
                .a11y_hidden(true)
                .children(rows)
        });
        let grid_layer = el()
            .absolute()
            .left(ox)
            .top(oy)
            .size(sheet.w, sheet.h)
            .ignore_pointer()
            .child(grid_layer);
        let still = cx.reduced_motion();

        let tell_bg = Rc::clone(&tell);
        let tell_key = Rc::clone(&tell);
        let mut stage = card_frame(
            t,
            CardStyle::Sunken,
            el().key(k.clone())
                .role(Role::Group)
                .label(self.label.clone())
                .value_text(format!("{:.0}%", z * 100.0))
                .size(size.w, size.h)
                .shrink(0.0)
                .clip()
                .focusable()
                .focus_ring(c.focus_ring)
                .cursor(match (&m.hover, m.tool) {
                    (Some(Hover::Item(_, Some(_))), _) => Cursor::Crosshair,
                    (Some(Hover::Wire(_)), _) => Cursor::Pointer,
                    (_, BoardTool::Hand) => Cursor::Grab,
                    (_, BoardTool::Select) => Cursor::Default,
                })
                .on_drag_with(move |s, a, ev| {
                    if get(s).drag_board(ev) {
                        tell_bg(s, a);
                    }
                })
                .on_wheel_with(move |s, _, ev| {
                    let m = get(s);
                    if (ev.mods.cmd || ev.mods.ctrl) && !still {
                        m.glide_zoom(ev.zoom_factor(), ev.at, ev.size);
                    } else {
                        m.view.handle_wheel(&ev);
                    }
                })
                .on_gesture_with(move |s, _, ev| {
                    if ev.pinch().is_some() {
                        let m = get(s);
                        m.glide = None;
                        m.view.handle_gesture(ev);
                    }
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = get(s);
                    let mod_key = ev.mods.cmd || ev.mods.ctrl;
                    if mod_key && !ev.mods.alt {
                        let edit = match ev.key.to_ascii_lowercase().as_str() {
                            "a" => m.select_all(),
                            "d" => m.duplicate_selected(),
                            "z" if ev.mods.shift => m.redo(),
                            "z" => m.undo(),
                            "y" => m.redo(),
                            _ => return false,
                        };
                        if edit {
                            tell_key(s, a);
                        }
                        return true;
                    }
                    if ev.mods.alt {
                        return false;
                    }
                    let n = if ev.mods.shift { 10.0 } else { 1.0 };
                    let centre = Point::new(size.w * 0.5, size.h * 0.5);
                    let edit = match ev.key.as_str() {
                        "ArrowLeft" => {
                            m.nudge(-n, 0.0);
                            true
                        }
                        "ArrowRight" => {
                            m.nudge(n, 0.0);
                            true
                        }
                        "ArrowUp" => {
                            m.nudge(0.0, -n);
                            true
                        }
                        "ArrowDown" => {
                            m.nudge(0.0, n);
                            true
                        }
                        "Delete" | "Backspace" => !m.delete_selection().is_empty(),
                        "Escape" if !m.selection.is_empty() || m.wire.is_some() => {
                            m.selection.clear();
                            m.wire = None;
                            true
                        }
                        "!" | "1" if ev.mods.shift => {
                            m.zoom_to_fit(size, false);
                            false
                        }
                        "@" | "2" if ev.mods.shift => {
                            m.zoom_to_fit(size, true);
                            false
                        }
                        "+" | "=" | "-" => {
                            let by = if ev.key == "-" { 0.8 } else { 1.25 };
                            if still {
                                m.view.zoom_at(by, centre, size);
                            } else {
                                m.glide_zoom(by, centre, size);
                            }
                            false
                        }
                        "0" => {
                            if still {
                                m.view.reset();
                            } else {
                                m.glide_home();
                            }
                            false
                        }
                        "h" => {
                            m.tool = BoardTool::Hand;
                            false
                        }
                        "v" => {
                            m.tool = BoardTool::Select;
                            false
                        }
                        _ => return false,
                    };
                    if edit {
                        tell_key(s, a);
                    }
                    true
                })
                .child(grid_layer),
        );
        if wired {
            stage = stage
                .on_pointer_move_with(move |s, a, at| {
                    if !get(s).hover_wiring(Some((at, size))) {
                        a.view_unchanged();
                    }
                })
                .on_hover_with(move |s, a, on| {
                    if on || !get(s).hover_wiring(None) {
                        a.view_unchanged();
                    }
                })
                .children(wires::wires(cx, &k, m, &eye));
        }
        let open_menu = self.menu.as_ref().map(|menu| menu.get);
        if let Some(menu) = open_menu {
            stage = stage.has_popup(Popup::Menu).on_context_menu(move |s, ev| {
                let m = get(s);
                if !ev.keyboard {
                    m.choose_hovered();
                }
                if m.wire.is_some() || !m.selection.is_empty() {
                    menu(s).open_at(ev.at);
                }
            });
        }
        // While a zoom glides, a frame clock moves it; it is gone when the board is still.
        if m.moving() {
            stage = stage.child(
                el().key(format!("{k}:tick"))
                    .absolute()
                    .size(0.0, 0.0)
                    .on_interval_with(1.0 / 120.0, move |s, a| get(s).step(a.elapsed())),
            );
        }

        // Items, scaled about their centres to the board's zoom. Off-screen unselected items are
        // culled so large boards keep frame times flat while panning/zooming.
        let cull_pad = 64.0;
        let picked: HashSet<&str> = m.selection.iter().map(String::as_str).collect();
        for it in &m.items {
            let chosen = picked.contains(it.id.as_str());
            let f = it.frame;
            let centre = eye.at(Point::new(f.cx(), f.cy()));
            let half_w = f.w * z * 0.5;
            let half_h = f.h * z * 0.5;
            if !chosen
                && (centre.x + half_w < -cull_pad
                    || centre.x - half_w > size.w + cull_pad
                    || centre.y + half_h < -cull_pad
                    || centre.y - half_h > size.h + cull_pad)
            {
                continue;
            }
            let body = match &self.item_view {
                Some(view) => view(it, chosen),
                None => card_frame(t, CardStyle::Raised, col())
                    .pad(t.spacing.s2)
                    .child(
                        text(it.label.clone())
                            .font_size(t.text.sm.size)
                            .color(c.text_strong),
                    ),
            };
            let id = it.id.clone();
            let id_press = it.id.clone();
            let tell_item = Rc::clone(&tell);
            let tell_press = Rc::clone(&tell);
            let mut item = el()
                .key(format!("{k}:item:{}", it.id))
                .role(Role::Button)
                .label(it.label.clone())
                .selected(chosen)
                .absolute()
                .left(centre.x - f.w * 0.5)
                .top(centre.y - f.h * 0.5)
                .size(f.w, f.h)
                .scale(z)
                .cursor(match &m.hover {
                    Some(Hover::Item(id, Some(_))) if *id == it.id => Cursor::Crosshair,
                    _ => Cursor::Grab,
                })
                .on_drag_with(move |s, a, ev| {
                    if get(s).drag_item(&id, ev) {
                        tell_item(s, a);
                    }
                })
                .on_press_with(move |s, a| {
                    if get(s).click_item(&id_press, a.mods().shift) {
                        tell_press(s, a);
                    }
                })
                .child(body.w_full().h_full());
            if let Some(menu) = open_menu {
                let id = it.id.clone();
                item = item.has_popup(Popup::Menu).on_context_menu(move |s, ev| {
                    let m = get(s);
                    if !m.selection.contains(&id) {
                        m.select(&id, false);
                    }
                    menu(s).open_at(ev.at);
                });
            }
            if f.rotation_deg != 0.0 {
                item = item.rotate(f.rotation_deg);
            }
            if chosen && self.outlines {
                // Over what it shows, which a line of its own would push in.
                item = item.child(
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(f.w, f.h)
                        .border(1.5 / z.max(1e-3), c.accent)
                        .ignore_pointer()
                        .a11y_hidden(true),
                );
            }
            stage = stage.child(item);
        }

        if let Some(BoardMenu {
            at: Some(at),
            get: menu,
            items,
        }) = self.menu
        {
            let close: Action<S> = Rc::new(move |s, _| menu(s).close());
            let key = format!("{k}:menu");
            stage = stage.child(menu_at(cx, &key, MenuAt::Point(at), items, close));
        }

        // Guides of a move in progress, in screen px.
        if !m.guides.is_empty() {
            let to = |p: Point| eye.at(p);
            let guides: Vec<SnapGuide> = m
                .guides
                .iter()
                .map(|g| {
                    let (pos, a, b) = match g.axis {
                        SnapAxis::Vertical => (
                            to(Point::new(g.position, g.start)).x,
                            to(Point::new(g.position, g.start)).y,
                            to(Point::new(g.position, g.end)).y,
                        ),
                        SnapAxis::Horizontal => (
                            to(Point::new(g.start, g.position)).y,
                            to(Point::new(g.start, g.position)).x,
                            to(Point::new(g.end, g.position)).x,
                        ),
                    };
                    let mid = g.gap_mid.map(|v| match g.axis {
                        SnapAxis::Vertical => to(Point::new(g.position, v)).y,
                        SnapAxis::Horizontal => to(Point::new(v, g.position)).x,
                    });
                    SnapGuide {
                        axis: g.axis,
                        position: pos,
                        start: a,
                        end: b,
                        gap_px: g.gap_px,
                        gap_mid: mid,
                    }
                })
                .collect();
            stage = stage.child(SnapGuides::new(guides, size.w, size.h).build(cx));
        }

        // The marquee.
        if let Some(r) = m.marquee() {
            let a = eye.at(Point::new(r.x, r.y));
            let b = eye.at(Point::new(r.x + r.w, r.y + r.h));
            stage = stage.child(
                el().key(format!("{k}:marquee"))
                    .absolute()
                    .left(a.x)
                    .top(a.y)
                    .size(b.x - a.x, b.y - a.y)
                    .fill(c.accent.with_alpha(0.08))
                    .border(1.0, c.accent)
                    .a11y_hidden(true),
            );
        }

        // Handles on the one chosen item, in screen px so they keep their size.
        if let [only] = m.selection.as_slice()
            && let Some(index) = m.items.iter().position(|i| &i.id == only)
            && m.items[index].frame.rotation_deg == 0.0
        {
            let f = m.items[index].frame;
            let a = eye.at(Point::new(f.x, f.y));
            let b = eye.at(Point::new(f.right(), f.bottom()));
            for h in ResizeHandle::ALL {
                if !m.items[index].has_handle(h, z) {
                    continue;
                }
                let (fx, fy) = h.anchor();
                let (x, y) = (a.x + (b.x - a.x) * fx, a.y + (b.y - a.y) * fy);
                let tell_h = Rc::clone(&tell);
                stage = stage.child(
                    el().key(format!("{k}:handle:{}", h.id()))
                        .absolute()
                        .left(x - 5.0)
                        .top(y - 5.0)
                        .size(10.0, 10.0)
                        .radius(t.radii.small * 0.5)
                        .fill(c.raised)
                        .border(1.5, c.accent)
                        .cursor(h.cursor())
                        .a11y_hidden(true)
                        .on_drag_with(move |s, a, ev| {
                            if get(s).drag_handle(index, h, ev) {
                                tell_h(s, a);
                            }
                        }),
                );
            }
        }

        if wired {
            stage = stage.children(wires::wiring(cx, &k, m, &eye));
        }

        if let Some(label) = self.minimap {
            stage = stage.child(minimap(cx, &k, label, m, size, get));
        }

        if let Some((select, hand)) = self.tool_labels {
            let tool = |suffix: &str, words: String, which: BoardTool| {
                Button::new(format!("{k}:tool:{suffix}"), words)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .selected(m.tool == which)
                    .on_press(move |s, _| get(s).tool = which)
                    .build(cx)
            };
            stage = stage.child(
                row()
                    .absolute()
                    .start(8.0)
                    .top(8.0)
                    .gap(2.0)
                    .pad(2.0)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .radius(t.radii.small)
                    .child(tool("select", select, BoardTool::Select))
                    .child(tool("hand", hand, BoardTool::Hand)),
            );
        }

        stage
    }
}

/// The overview of a board of `size`: the items and the part in view, fitted into a small
/// box in the lower end corner. A press or a drag in it brings the point under it to the middle.
fn minimap<S: 'static>(
    cx: &Cx,
    k: &str,
    label: String,
    m: &BoardModel,
    size: Size,
    get: fn(&mut S) -> &mut BoardModel,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let (w, h) = (152.0f32, 96.0f32);
    let pad = 8.0;
    let tl = m.to_world(Point::new(0.0, 0.0), size);
    let br = m.to_world(Point::new(size.w, size.h), size);
    let seen = CanvasBox::new(tl.x, tl.y, br.x - tl.x, br.y - tl.y);
    // Fitted to the items and the board unmoved, not to the part in view, so the overview
    // holds still while it pans the board.
    let home = CanvasBox::new(0.0, 0.0, size.w, size.h);
    let all = bounds_of(m.items.iter().map(|i| i.frame).chain([home])).unwrap_or(home);
    let scale = ((w - pad * 2.0) / all.w.max(1.0)).min((h - pad * 2.0) / all.h.max(1.0));
    // The world box drawn centred in the minimap.
    let (ox, oy) = (
        (w - all.w * scale) * 0.5 - all.x * scale,
        (h - all.h * scale) * 0.5 - all.y * scale,
    );
    let item_ink = c.text_faint.with_alpha(0.55);
    let accent = c.accent;
    let mini_ver = {
        let mut hs = DefaultHasher::new();
        (
            ox.to_bits(),
            oy.to_bits(),
            scale.to_bits(),
            [item_ink.r, item_ink.g, item_ink.b, item_ink.a].map(f32::to_bits),
            [accent.r, accent.g, accent.b, accent.a].map(f32::to_bits),
            m.selection.len(),
        )
            .hash(&mut hs);
        for it in &m.items {
            (
                &it.id,
                m.is_selected(&it.id),
                it.frame.x.to_bits(),
                it.frame.y.to_bits(),
                it.frame.w.to_bits(),
                it.frame.h.to_bits(),
            )
                .hash(&mut hs);
        }
        hs.finish()
    };
    let mini_items: Vec<(CanvasBox, bool)> = m
        .items
        .iter()
        .map(|it| (it.frame, m.is_selected(&it.id)))
        .collect();
    let mini_paths = memo(format!("{k}:minimap-items"), mini_ver, move || {
        let mut items = Path::new();
        let mut chosen = Path::new();
        for &(f, sel) in &mini_items {
            let p = if sel { &mut chosen } else { &mut items };
            let (x, y) = (ox + f.x * scale, oy + f.y * scale);
            let (fw, fh) = ((f.w * scale).max(2.0), (f.h * scale).max(2.0));
            p.move_to(Point::new(x, y));
            p.line_to(Point::new(x + fw, y));
            p.line_to(Point::new(x + fw, y + fh));
            p.line_to(Point::new(x, y + fh));
            p.close();
        }
        let layer = |p: Path, ink: Color| {
            path(p)
                .view_box(Rect::new(0.0, 0.0, w, h))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(w, h)
                .path_fill(ink)
        };
        el().absolute()
            .left(0.0)
            .top(0.0)
            .size(w, h)
            .a11y_hidden(true)
            .child(layer(items, item_ink))
            .child(layer(chosen, accent))
    });
    let (vx, vy) = (ox + seen.x * scale, oy + seen.y * scale);
    el().key(format!("{k}:minimap"))
        .role(Role::Group)
        .label(label)
        .absolute()
        .end(8.0)
        .bottom(8.0)
        .size(w, h)
        .clip()
        .fill(c.raised.with_alpha(0.92))
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .cursor(Cursor::Default)
        .child(mini_paths)
        .child(
            el().absolute()
                .left(vx)
                .top(vy)
                .size(seen.w * scale, seen.h * scale)
                .fill(c.accent.with_alpha(0.08))
                .border(1.0, c.accent)
                .radius(2.0)
                .a11y_hidden(true),
        )
        .on_drag_with(move |s, _, ev| {
            // The point under the pointer comes to the middle of the board.
            let m = get(s);
            m.glide = None;
            let world = Point::new((ev.at.x - ox) / scale, (ev.at.y - oy) / scale);
            let z = m.view.zoom;
            m.view.pan_x = -z * (world.x - size.w * 0.5);
            m.view.pan_y = -z * (world.y - size.h * 0.5);
        })
}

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
    fn a_handle_moves_only_its_edges_and_stops_short_of_the_far_side() {
        let b = CanvasBox::new(10.0, 20.0, 100.0, 50.0);
        let r = resize_box(b, ResizeHandle::SouthEast, 30.0, -10.0);
        assert_eq!((r.x, r.y, r.w, r.h), (10.0, 20.0, 130.0, 40.0));
        let r = resize_box(b, ResizeHandle::West, 25.0, 99.0);
        assert_eq!((r.x, r.y, r.w, r.h), (35.0, 20.0, 75.0, 50.0));
        let r = resize_box(b, ResizeHandle::NorthWest, 500.0, 500.0);
        assert_eq!((r.w, r.h), (MIN_SIDE, MIN_SIDE));
        assert_eq!((r.right(), r.bottom()), (b.right(), b.bottom()));
    }

    #[test]
    fn the_marquee_takes_what_it_touches() {
        let items = [
            BoardItem::new("a", "A", CanvasBox::new(0.0, 0.0, 40.0, 40.0)),
            BoardItem::new("b", "B", CanvasBox::new(100.0, 0.0, 40.0, 40.0)),
            BoardItem::new("c", "C", CanvasBox::new(30.0, 30.0, 40.0, 40.0)),
        ];
        assert_eq!(
            items_in_rect(&items, Rect::new(35.0, 35.0, 10.0, 10.0)),
            ["a", "c"]
        );
        assert!(items_in_rect(&items, Rect::new(45.0, 0.0, 10.0, 10.0)).is_empty());
        let b = bounds_of(items.iter().map(|i| i.frame)).unwrap();
        assert_eq!((b.x, b.y, b.right(), b.bottom()), (0.0, 0.0, 140.0, 70.0));
        assert!(bounds_of([]).is_none());
    }

    #[test]
    fn the_grid_keeps_its_density_across_zoom_bands() {
        assert_eq!(grid_step(24.0, 1.0), 24.0);
        assert_eq!(grid_step(24.0, 0.25), 12.0);
        assert_eq!(grid_step(24.0, 3.0), 36.0);
        for z in [0.1, 0.33, 0.7, 1.9, 5.0, 8.0] {
            let s = grid_step(24.0, z);
            assert!((12.0..=48.0).contains(&s), "{z}: {s}");
        }
    }

    #[test]
    fn a_gliding_zoom_keeps_the_point_under_the_pointer_and_comes_home() {
        let size = Size::new(600.0, 400.0);
        let mut m = BoardModel::new(Vec::new());
        let at = Point::new(450.0, 120.0);
        let under = m.to_world(at, size);
        m.glide_zoom(1.25, at, size);
        m.glide_zoom(1.25, at, size);
        let mut frames = 0;
        while m.moving() {
            m.step(1.0 / 60.0);
            let back = m.to_screen(under, size);
            assert!((back.x - at.x).abs() < 0.01 && (back.y - at.y).abs() < 0.01);
            frames += 1;
            assert!(frames < 120);
        }
        assert!(frames > 3 && (m.view.zoom - 1.5625).abs() < 1e-4);
        m.glide_home();
        for _ in 0..120 {
            m.step(1.0 / 60.0);
        }
        assert!(!m.moving());
        assert_eq!((m.view.zoom, m.view.pan_x, m.view.pan_y), (1.0, 0.0, 0.0));
    }

    #[test]
    fn world_and_screen_points_map_both_ways() {
        let size = Size::new(400.0, 300.0);
        let mut m = BoardModel::new(Vec::new());
        m.view.pan_x = 13.0;
        m.view.pan_y = -7.0;
        m.view.zoom = 2.5;
        let p = Point::new(31.0, 220.0);
        let back = m.to_world(m.to_screen(p, size), size);
        assert!((back.x - p.x).abs() < 1e-3 && (back.y - p.y).abs() < 1e-3);
    }

    #[test]
    fn a_moving_item_snaps_to_another_and_shows_a_guide() {
        let mut m = BoardModel::new(vec![
            BoardItem::new("a", "A", CanvasBox::new(0.0, 0.0, 40.0, 40.0)),
            BoardItem::new("b", "B", CanvasBox::new(100.0, 100.0, 40.0, 40.0)),
        ]);
        let ev = |phase, dx, dy| DragEvent {
            phase,
            dx,
            dy,
            at: Point::new(0.0, 0.0),
            size: Size::new(400.0, 300.0),
            within: Size::new(400.0, 300.0),
            rtl: false,
        };
        m.drag_item("b", ev(DragPhase::Start, 0.0, 0.0));
        assert_eq!(m.selection, ["b"]);
        // 3 px from lining up its left edge with A's: it snaps.
        m.drag_item("b", ev(DragPhase::Move, -97.0, 0.0));
        assert_eq!(m.items[1].frame.x, 0.0);
        assert!(m.guides().iter().any(|g| g.axis == SnapAxis::Vertical));
        m.drag_item("b", ev(DragPhase::Move, -60.0, 0.0));
        assert_eq!(m.items[1].frame.x, 40.0, "its left edge on A's right edge");
        m.drag_item("b", ev(DragPhase::Move, -80.0, 0.0));
        assert_eq!(m.items[1].frame.x, 20.0, "its centre on A's centre");
        assert!(m.drag_item("b", ev(DragPhase::End, -80.0, 0.0)));
        assert!(m.guides().is_empty());
    }

    #[test]
    fn undo_redo_duplicate_select_all_and_zoom_to_fit() {
        let mut m = BoardModel::new(vec![
            BoardItem::new("a", "A", CanvasBox::new(0.0, 0.0, 100.0, 80.0)),
            BoardItem::new("b", "B", CanvasBox::new(220.0, 160.0, 100.0, 80.0)),
        ]);
        assert!(m.select_all());
        assert_eq!(m.selection.len(), 2);

        m.selection = vec!["a".into()];
        assert!(m.duplicate_selected());
        assert_eq!(m.items.len(), 3);
        assert_eq!(m.selection.len(), 1);
        let dup_id = m.selection[0].clone();
        assert_ne!(dup_id, "a");

        assert!(m.undo());
        assert_eq!(m.items.len(), 2);
        assert!(m.redo());
        assert_eq!(m.items.len(), 3);

        m.zoom_to_fit(Size::new(640.0, 400.0), false);
        for _ in 0..120 {
            if !m.moving() {
                break;
            }
            m.step(1.0 / 60.0);
        }
        assert!(m.view.zoom >= 0.25 && m.view.zoom <= 4.0);
    }
}
