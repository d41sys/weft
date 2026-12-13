//! Vector annotation overlay over a [`Picture`] ([`AnnotatedImage`]), supporting freehand pen,
//! translucent marker, box, ellipse, directional arrow, opaque redaction block, numbered step pin,
//! and positioned text callouts in normalized `0.0..=1.0` coordinates.
//!
//! All coordinates are sanitized against `NaN`/`Infinity` and clamped to `0.0..=1.0`, zero-area
//! canvases are guarded before projection, and annotation/point counts are bounded by
//! [`MAX_ANNOTATIONS`] and [`MAX_ANNOTATION_POINTS`].

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, ColorExt, Cx, El, Family, ImageFit, Join, Key, Path, Picture, Point,
    Rect, Role, col, el, image, path, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Action, Handler, Press, Pressing, pressable, tone_color, tone_ink, tone_tint};
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Hard cap on rendered annotations per [`AnnotatedImage`].
pub const MAX_ANNOTATIONS: usize = 256;

/// Hard cap on vertices rendered per freehand stroke (`Pen` or `Marker`).
pub const MAX_ANNOTATION_POINTS: usize = 4_096;

/// Sanitizes a normalized coordinate to `0.0..=1.0`, mapping non-finite values to `0.0`.
pub fn sanitize_norm(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_stroke(px: f32, default: f32) -> f32 {
    if px.is_finite() {
        px.clamp(1.0, 32.0)
    } else {
        default
    }
}

/// One vector or callout annotation in normalized `0.0..=1.0` image coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum ImageAnnotation {
    /// Crisp freehand polyline stroke.
    Pen {
        /// Normalized `(x, y)` stroke vertices (capped at [`MAX_ANNOTATION_POINTS`]).
        points: Vec<(f32, f32)>,
        /// Semantic colour tone.
        tone: Tone,
        /// Stroke thickness in logical px.
        stroke: f32,
    },
    /// Wide translucent highlighter stroke.
    Marker {
        /// Normalized `(x, y)` stroke vertices (capped at [`MAX_ANNOTATION_POINTS`]).
        points: Vec<(f32, f32)>,
        /// Semantic colour tone.
        tone: Tone,
        /// Stroke thickness in logical px.
        stroke: f32,
    },
    /// Stroked rectangle callout (`x`, `y`, `w`, `h` in `0.0..=1.0`).
    Box {
        /// Normalized left edge.
        x: f32,
        /// Normalized top edge.
        y: f32,
        /// Normalized width.
        w: f32,
        /// Normalized height.
        h: f32,
        /// Semantic colour tone.
        tone: Tone,
        /// Stroke thickness in logical px.
        stroke: f32,
    },
    /// Stroked ellipse callout centred at `(cx, cy)` with radii `(rx, ry)` in `0.0..=1.0`.
    Ellipse {
        /// Normalized centre X.
        cx: f32,
        /// Normalized centre Y.
        cy: f32,
        /// Normalized horizontal radius.
        rx: f32,
        /// Normalized vertical radius.
        ry: f32,
        /// Semantic colour tone.
        tone: Tone,
        /// Stroke thickness in logical px.
        stroke: f32,
    },
    /// Directional arrow from `from` to `to` with an open chevron head.
    Arrow {
        /// Normalized start point `(x, y)`.
        from: (f32, f32),
        /// Normalized tip point `(x, y)`.
        to: (f32, f32),
        /// Semantic colour tone.
        tone: Tone,
        /// Stroke thickness in logical px.
        stroke: f32,
    },
    /// Solid opaque redaction block masking sensitive image pixels.
    Redact {
        /// Normalized left edge.
        x: f32,
        /// Normalized top edge.
        y: f32,
        /// Normalized width.
        w: f32,
        /// Normalized height.
        h: f32,
    },
    /// Numbered circular step marker positioned at `(x, y)`.
    Step {
        /// Normalized centre X.
        x: f32,
        /// Normalized centre Y.
        y: f32,
        /// Step number displayed inside the badge.
        number: u32,
        /// Semantic colour tone.
        tone: Tone,
    },
    /// Positioned text callout pill anchored at `(x, y)`.
    Text {
        /// Normalized anchor X.
        x: f32,
        /// Normalized anchor Y.
        y: f32,
        /// Caller-supplied callout copy.
        body: String,
        /// Semantic colour tone.
        tone: Tone,
    },
}

/// Caller-supplied words for [`AnnotatedImage`] (zero hardcoded English in the kit).
#[derive(Clone)]
pub struct AnnotatedImageLabels {
    /// Accessible title describing the image stage.
    pub name: String,
    /// Label for the toggle-overlay button.
    pub toggle_overlay: String,
    /// Label for the undo button.
    pub undo: String,
    /// Label for the clear-all button.
    pub clear: String,
    /// Formats the annotation count shown in the toolbar.
    pub count: Rc<dyn Fn(usize) -> String>,
}

impl Default for AnnotatedImageLabels {
    fn default() -> AnnotatedImageLabels {
        AnnotatedImageLabels {
            name: String::new(),
            toggle_overlay: String::new(),
            undo: String::new(),
            clear: String::new(),
            count: Rc::new(|n| n.to_string()),
        }
    }
}

/// Renders a [`Picture`] beneath a bounded vector and callout overlay of [`ImageAnnotation`]s.
pub struct AnnotatedImage<S> {
    key: Key,
    picture: Picture,
    labels: AnnotatedImageLabels,
    annotations: Vec<ImageAnnotation>,
    width: f32,
    height: f32,
    show_annotations: bool,
    selected: Option<usize>,
    on_select: Option<Handler<S, usize>>,
    on_toggle_overlay: Option<Action<S>>,
    on_undo: Option<Action<S>>,
    on_clear: Option<Action<S>>,
}

impl<S: 'static> AnnotatedImage<S> {
    /// Creates an annotated image stage displaying `picture` with `labels`.
    pub fn new(
        key: impl Into<Key>,
        picture: Picture,
        labels: AnnotatedImageLabels,
    ) -> AnnotatedImage<S> {
        AnnotatedImage {
            key: key.into(),
            picture,
            labels,
            annotations: Vec::new(),
            width: 480.0,
            height: 280.0,
            show_annotations: true,
            selected: None,
            on_select: None,
            on_toggle_overlay: None,
            on_undo: None,
            on_clear: None,
        }
    }

    /// Sets the annotations to render (bounded at [`MAX_ANNOTATIONS`]).
    pub fn annotations(mut self, items: impl IntoIterator<Item = ImageAnnotation>) -> Self {
        self.annotations = items.into_iter().take(MAX_ANNOTATIONS).collect();
        self
    }

    /// Sets the stage dimensions in logical px (default `480 × 280`; non-finite or non-positive
    /// dimensions guard vector projection safely).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        };
        self.height = if height.is_finite() {
            height.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Shows or hides the annotation overlay (default `true`).
    pub fn show_annotations(mut self, on: bool) -> Self {
        self.show_annotations = on;
        self
    }

    /// Highlights the annotation at `index` (for interactive step/text markers).
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Called when a selectable annotation badge (`Step` or `Text`) is clicked.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Adds a toolbar toggle button to show/hide the annotation overlay.
    pub fn on_toggle_overlay(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_toggle_overlay = Some(Rc::new(f));
        self
    }

    /// Adds an undo toolbar button calling `f`.
    pub fn on_undo(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_undo = Some(Rc::new(f));
        self
    }

    /// Adds a clear-all toolbar button calling `f`.
    pub fn on_clear(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }

    /// Builds the annotated image element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let count = self.annotations.len().min(MAX_ANNOTATIONS);
        let w = self.width;
        let h = self.height;
        let can_project = w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite();

        let mut stage = el()
            .key(format!("{key_str}:stage"))
            .size(w, h)
            .shrink(0.0)
            .fill(c.sunken)
            .clip();

        if can_project {
            stage = stage.child(
                image(&self.picture)
                    .fit(ImageFit::Contain)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            );
        }

        if self.show_annotations && can_project {
            let view = Rect::new(0.0, 0.0, w, h);
            let proj = |nx: f32, ny: f32| Point::new(sanitize_norm(nx) * w, sanitize_norm(ny) * h);

            for (idx, ann) in self.annotations.iter().take(MAX_ANNOTATIONS).enumerate() {
                match ann {
                    ImageAnnotation::Pen {
                        points,
                        tone,
                        stroke,
                    } => {
                        if let Some(p) = build_polyline(points, proj) {
                            let col_val = tone_color(t, *tone);
                            stage = stage.child(
                                path(p)
                                    .view_box(view)
                                    .path_stroke(col_val, sanitize_stroke(*stroke, 2.5))
                                    .stroke_cap(Cap::Round)
                                    .stroke_join(Join::Round)
                                    .size(w, h)
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0),
                            );
                        }
                    }
                    ImageAnnotation::Marker {
                        points,
                        tone,
                        stroke,
                    } => {
                        if let Some(p) = build_polyline(points, proj) {
                            let col_val = tone_color(t, *tone).with_alpha(0.36);
                            stage = stage.child(
                                path(p)
                                    .view_box(view)
                                    .path_stroke(col_val, sanitize_stroke(*stroke, 12.0))
                                    .stroke_cap(Cap::Round)
                                    .stroke_join(Join::Round)
                                    .size(w, h)
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0),
                            );
                        }
                    }
                    ImageAnnotation::Box {
                        x,
                        y,
                        w: nw,
                        h: nh,
                        tone,
                        stroke,
                    } => {
                        let rx = sanitize_norm(*x) * w;
                        let ry = sanitize_norm(*y) * h;
                        let rw = (sanitize_norm(*nw) * w).min((w - rx).max(0.0));
                        let rh = (sanitize_norm(*nh) * h).min((h - ry).max(0.0));
                        if rw > 0.5 && rh > 0.5 {
                            let p = Path::rect(Rect::new(rx, ry, rw, rh));
                            let col_val = tone_color(t, *tone);
                            stage = stage.child(
                                path(p)
                                    .view_box(view)
                                    .path_stroke(col_val, sanitize_stroke(*stroke, 2.0))
                                    .stroke_join(Join::Round)
                                    .size(w, h)
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0),
                            );
                        }
                    }
                    ImageAnnotation::Ellipse {
                        cx: ecx,
                        cy: ecy,
                        rx: erx,
                        ry: ery,
                        tone,
                        stroke,
                    } => {
                        let center_x = sanitize_norm(*ecx) * w;
                        let center_y = sanitize_norm(*ecy) * h;
                        let rad_x = sanitize_norm(*erx) * w;
                        let rad_y = sanitize_norm(*ery) * h;
                        if rad_x > 0.5 && rad_y > 0.5 {
                            let rect = Rect::new(
                                (center_x - rad_x).max(0.0),
                                (center_y - rad_y).max(0.0),
                                (rad_x * 2.0).min(w),
                                (rad_y * 2.0).min(h),
                            );
                            let p = Path::ellipse(rect);
                            let col_val = tone_color(t, *tone);
                            stage = stage.child(
                                path(p)
                                    .view_box(view)
                                    .path_stroke(col_val, sanitize_stroke(*stroke, 2.0))
                                    .size(w, h)
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0),
                            );
                        }
                    }
                    ImageAnnotation::Arrow {
                        from,
                        to,
                        tone,
                        stroke,
                    } => {
                        let p0 = proj(from.0, from.1);
                        let p1 = proj(to.0, to.1);
                        let dx = p1.x - p0.x;
                        let dy = p1.y - p0.y;
                        let len = dx.hypot(dy);
                        if len > 1.0 {
                            let sw = sanitize_stroke(*stroke, 2.2);
                            let head_len = (sw * 4.5).clamp(8.0, 20.0).min(len * 0.45);
                            let angle = dy.atan2(dx);
                            let spread = 0.48_f32;
                            let left_pt = Point::new(
                                p1.x - head_len * (angle - spread).cos(),
                                p1.y - head_len * (angle - spread).sin(),
                            );
                            let right_pt = Point::new(
                                p1.x - head_len * (angle + spread).cos(),
                                p1.y - head_len * (angle + spread).sin(),
                            );
                            let mut p = Path::new();
                            p.move_to(p0);
                            p.line_to(p1);
                            p.move_to(left_pt);
                            p.line_to(p1);
                            p.line_to(right_pt);
                            let col_val = tone_color(t, *tone);
                            stage = stage.child(
                                path(p)
                                    .view_box(view)
                                    .path_stroke(col_val, sw)
                                    .stroke_cap(Cap::Round)
                                    .stroke_join(Join::Round)
                                    .size(w, h)
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0),
                            );
                        }
                    }
                    ImageAnnotation::Redact { x, y, w: nw, h: nh } => {
                        let rx = sanitize_norm(*x) * w;
                        let ry = sanitize_norm(*y) * h;
                        let rw = (sanitize_norm(*nw) * w).min((w - rx).max(0.0));
                        let rh = (sanitize_norm(*nh) * h).min((h - ry).max(0.0));
                        if rw > 0.5 && rh > 0.5 {
                            let p = Path::rect(Rect::new(rx, ry, rw, rh));
                            stage = stage.child(
                                path(p)
                                    .view_box(view)
                                    .path_fill(if t.scheme.is_dark() {
                                        c.page
                                    } else {
                                        c.text_strong
                                    })
                                    .size(w, h)
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0),
                            );
                        }
                    }
                    ImageAnnotation::Step { x, y, number, tone } => {
                        let px = (sanitize_norm(*x) * w - 11.0).clamp(0.0, (w - 22.0).max(0.0));
                        let py = (sanitize_norm(*y) * h - 11.0).clamp(0.0, (h - 22.0).max(0.0));
                        let is_sel = self.selected == Some(idx);
                        let bg = c
                            .raised
                            .mix(tone_tint(t, *tone).with_alpha(1.0), tone_tint(t, *tone).a);
                        let border_col = tone_color(t, *tone);
                        let ink_col = tone_ink(t, *tone);
                        let mut pin = row()
                            .key(format!("{key_str}:ann:{idx}"))
                            .size(22.0, 22.0)
                            .center()
                            .radius(t.radii.pill)
                            .fill(bg)
                            .border(if is_sel { 2.0 } else { 1.5 }, border_col)
                            .absolute()
                            .left(px)
                            .top(py)
                            .child(
                                text(number.to_string())
                                    .family(Family::Mono)
                                    .tabular_nums()
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.bold)
                                    .color(ink_col),
                            );
                        if let Some(cb) = &self.on_select {
                            let f = Rc::clone(cb);
                            pin = pressable(
                                t,
                                pin.role(Role::Button)
                                    .label(number.to_string())
                                    .press(t, Press::Compact)
                                    .on_press_with(move |s, a| f(s, a, idx)),
                                false,
                            );
                        }
                        stage = stage.child(pin);
                    }
                    ImageAnnotation::Text { x, y, body, tone } => {
                        let px = (sanitize_norm(*x) * w).clamp(0.0, (w - 24.0).max(0.0));
                        let py = (sanitize_norm(*y) * h).clamp(0.0, (h - 22.0).max(0.0));
                        let is_sel = self.selected == Some(idx);
                        let bg = c
                            .raised
                            .mix(tone_tint(t, *tone).with_alpha(1.0), tone_tint(t, *tone).a);
                        let border_col = tone_color(t, *tone);
                        let ink_col = tone_ink(t, *tone);
                        let mut callout = row()
                            .key(format!("{key_str}:ann:{idx}"))
                            .pad_xy(t.spacing.s1 * 1.75, t.spacing.s1 * 0.75)
                            .align(Align::Center)
                            .radius(t.radii.small)
                            .fill(bg)
                            .border(if is_sel { 2.0 } else { 1.0 }, border_col)
                            .absolute()
                            .left(px)
                            .top(py)
                            .child(
                                text(body.clone())
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(ink_col),
                            );
                        if let Some(cb) = &self.on_select {
                            let f = Rc::clone(cb);
                            callout = pressable(
                                t,
                                callout
                                    .role(Role::Button)
                                    .label(body.clone())
                                    .press(t, Press::Standard)
                                    .on_press_with(move |s, a| f(s, a, idx)),
                                false,
                            );
                        }
                        stage = stage.child(callout);
                    }
                }
            }
        }

        let has_toolbar = self.on_toggle_overlay.is_some()
            || self.on_undo.is_some()
            || self.on_clear.is_some()
            || !self.labels.name.is_empty();

        let mut body_col = col().clip();
        if has_toolbar {
            let mut bar = row()
                .w(w.max(180.0))
                .pad_xy(
                    (t.spacing.s2 + t.spacing.s3) * 0.5,
                    (t.spacing.s1 + t.spacing.s2) * 0.5,
                )
                .gap(t.spacing.s2)
                .align(Align::Center)
                .fill(c.sunken)
                .child(
                    Text::new(self.labels.name.clone())
                        .size(TypeSize::Xs)
                        .weight(TypeWeight::Semibold)
                        .ink(TextInk::Strong)
                        .build(cx)
                        .grow(1.0),
                )
                .child(
                    Text::new((self.labels.count)(count))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .mono(true)
                        .build(cx),
                );
            if let Some(cb) = self.on_toggle_overlay {
                bar = bar.child(
                    Button::new(
                        format!("{key_str}:toggle"),
                        self.labels.toggle_overlay.clone(),
                    )
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .icon(if self.show_annotations {
                        Builtin::Eye
                    } else {
                        Builtin::EyeOff
                    })
                    .on_press(move |s, a| cb(s, a))
                    .build(cx),
                );
            }
            if let Some(cb) = self.on_undo {
                bar = bar.child(
                    Button::new(format!("{key_str}:undo"), self.labels.undo.clone())
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .icon(Builtin::Undo)
                        .disabled(count == 0)
                        .on_press(move |s, a| cb(s, a))
                        .build(cx),
                );
            }
            if let Some(cb) = self.on_clear {
                bar = bar.child(
                    Button::new(format!("{key_str}:clear"), self.labels.clear.clone())
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .icon(Builtin::Trash)
                        .disabled(count == 0)
                        .on_press(move |s, a| cb(s, a))
                        .build(cx),
                );
            }
            body_col = body_col.child(bar).child(Divider::horizontal().build(cx));
        }
        body_col = body_col.child(stage);

        card_frame(t, CardStyle::Panel, body_col)
            .key(self.key)
            .w(w.max(180.0))
            .role(Role::Region)
            .label(self.labels.name)
    }
}

fn build_polyline(points: &[(f32, f32)], proj: impl Fn(f32, f32) -> Point) -> Option<Path> {
    let mut iter = points.iter().take(MAX_ANNOTATION_POINTS);
    let &(fx, fy) = iter.next()?;
    let first = proj(fx, fy);
    let mut p = Path::new();
    p.move_to(first);
    let mut had_more = false;
    for &(x, y) in iter {
        p.line_to(proj(x, y));
        had_more = true;
    }
    if !had_more {
        p.line_to(Point::new(first.x + 0.5, first.y + 0.5));
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_norm_clamps_and_handles_non_finite() {
        assert_eq!(sanitize_norm(-0.5), 0.0);
        assert_eq!(sanitize_norm(1.75), 1.0);
        assert_eq!(sanitize_norm(0.42), 0.42);
        assert_eq!(sanitize_norm(f32::NAN), 0.0);
        assert_eq!(sanitize_norm(f32::INFINITY), 0.0);
        assert_eq!(sanitize_norm(f32::NEG_INFINITY), 0.0);
    }

    #[test]
    fn caps_annotations_and_stroke_points() {
        let many: Vec<ImageAnnotation> = (0..500)
            .map(|i| ImageAnnotation::Step {
                x: 0.5,
                y: 0.5,
                number: i,
                tone: Tone::Accent,
            })
            .collect();
        let img = AnnotatedImage::<()>::new(
            "img",
            Picture::from_bytes(Vec::<u8>::new()),
            AnnotatedImageLabels::default(),
        )
        .annotations(many);
        assert_eq!(img.annotations.len(), MAX_ANNOTATIONS);

        let huge_stroke: Vec<(f32, f32)> = (0..10_000).map(|i| (i as f32 * 0.0001, 0.5)).collect();
        assert!(build_polyline(&huge_stroke, |x, y| Point::new(x * 100.0, y * 100.0)).is_some());
    }
}
